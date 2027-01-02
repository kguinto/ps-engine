//! Records scenarios on Showdown, and checks the engine against the recordings.
//!
//! Recording runs `parity/harness/src/record.ts` with the Showdown builds there
//! are, in one process per CPU core, each taking every nth scenario. Once those are done, a
//! new set of processes does the same for the random battles. Battles share processes
//! because starting Node and loading Showdown takes far longer than playing one. The files
//! don't depend on how the work was shared.
//!
//! `check` runs the `parity` crate's own program, built with the `parity` profile:
//! optimized, but still checking for overflow. It's a separate program so that the
//! other commands don't wait for the engine to compile.
//!
//! `view` traces a recording on Showdown with `parity/harness/src/view.ts`, has the
//! `parity` program lay it out, and shows it in the terminal or writes a page. `views`
//! does the same for many battles at once, tracing them all in one run of the harness
//! and laying them out in one run of `parity`, which also writes the pages around them.
//! Their files go in `.cache/parity/views/`.
//!
//! CI publishes views as a website in two halves. `views --data` only writes each
//! view's data, which needs Showdown and the engine. `site` only draws it, so it can run
//! with other code, on another machine. `.github/workflows/parity-site.yml` says why
//! they're apart.
//!
//! `nightly-issue` hands its arguments to the `parity` program, which decides what
//! `.github/workflows/nightly-random-battles.yml` tells GitHub.

use std::fs;
use std::path::{Path, PathBuf};
use std::thread;

use crate::checker::{self, Runs};
use crate::{coverage, harness, repo, root, showdown, showdown_changes};

/// How many random battles there are. They're made from their numbers, so they don't
/// have to be kept in the repo.
pub(crate) const RANDOM_BATTLES: &str = "1000";

/// Records the named scenarios, or every scenario and the random battles, and then
/// measures what they all exercise and checks that Showdown's code is as it was checked.
pub fn record(names: &[&str]) -> Result<(), String> {
    let versions = showdown::versions_json()?;
    record_scenarios(&versions, &scenarios(names)?)?;
    if names.is_empty() {
        println!("{RANDOM_BATTLES} random battles");
        let folder = repo().random_battles();
        if folder.exists() {
            fs::remove_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        }
        let to = folder.display().to_string();
        in_parts(cores(), |part, parts| {
            let (part, parts) = (part.to_string(), parts.to_string());
            harness::node(
                "record",
                &["random", &versions, RANDOM_BATTLES, &to, &part, &parts],
            )
        })?;
        repo().mark_random_battles_recorded()?;
        coverage::write()?;
        // So that CI, which records everything, fails if the newest build's code isn't as
        // parity/showdown-code.txt says it was checked.
        showdown_changes::check(None).map_err(|e| {
            format!(
                "{e}\nThe recording itself succeeded: only parity/showdown-code.txt is out of \
                 date. `cargo xtask parity showdown-changes` shows what changed, and \
                 `cargo xtask parity showdown-changes --write` accepts it once the port is \
                 checked again."
            )
        })?;
    } else {
        println!("to update exercised.json too, run `cargo xtask parity coverage`");
    }
    Ok(())
}

/// Counts which pairs of effects Showdown asks about the same event together, in every
/// scenario and random battle, and writes them to `.cache/parity/pairs.json`.
pub fn pairs() -> Result<(), String> {
    let repo = repo();
    if !repo.random_battles_are_recorded() {
        return Err(
            "the random battles aren't recorded: run `cargo xtask parity record`".to_owned(),
        );
    }
    let path = |path: PathBuf| path.display().to_string();
    let output = path(repo.views().with_file_name("pairs.json"));
    harness::node(
        "pairs",
        &[
            &showdown::versions_json()?,
            &path(root().join("parity")),
            &path(repo.random_battles()),
            &output,
        ],
    )
}

/// Records scenarios. If some fail, the rest are still recorded. The harness prints which
/// ones failed and why, so the error doesn't repeat them.
fn record_scenarios(versions: &str, scenarios: &[PathBuf]) -> Result<(), String> {
    println!("{} scenarios", scenarios.len());
    let repo = repo();
    in_parts(cores().min(scenarios.len()), |part, parts| {
        let files: Vec<String> = scenarios
            .iter()
            .skip(part)
            .step_by(parts)
            .flat_map(|scenario| {
                let output = repo.recording(&repo.scenario_name(scenario));
                [scenario.display().to_string(), output.display().to_string()]
            })
            .collect();
        let files: Vec<&str> = files.iter().map(String::as_str).collect();
        harness::node(
            "record",
            &[&["scenario", versions][..], &files[..]].concat(),
        )
    })
    .map_err(|_| "couldn't record every scenario: the errors are above".to_owned())
}

/// How many processes to record with.
pub(crate) fn cores() -> usize {
    thread::available_parallelism().map_or(1, usize::from)
}

/// Runs `work` for each part at the same time, giving it the part, counted from 0, and how
/// many there are. Every part finishes, even if another fails.
pub(crate) fn in_parts(
    parts: usize,
    work: impl Fn(usize, usize) -> Result<(), String> + Sync,
) -> Result<(), String> {
    let work = &work;
    thread::scope(|scope| {
        let workers: Vec<_> = (0..parts)
            .map(|part| scope.spawn(move || work(part, parts)))
            .collect();
        workers
            .into_iter()
            .try_for_each(|worker| worker.join().expect("a recording panicked"))
    })
}

/// Finds a seed that gives each named scenario what it expects, and puts it in the
/// scenario.
pub fn find_seed(names: &[&str]) -> Result<(), String> {
    let versions = showdown::versions_json()?;
    let mut failed = 0;
    for scenario in scenarios(names)? {
        let from = scenario.display().to_string();
        failed += usize::from(harness::node("record", &["find-seed", &versions, &from]).is_err());
    }
    match failed {
        0 => Ok(()),
        n => Err(format!("no seed found for {n} scenarios")),
    }
}

/// Checks the engine. This is a separate program, so that the other commands don't
/// have to wait for the engine to compile. `--wasm` runs it as WebAssembly.
pub fn check(args: &[&str]) -> Result<(), String> {
    let (runs, args) = Runs::from_args(args);
    let paths = in_repo(&args);
    let mut args: Vec<&str> = paths.iter().map(String::as_str).collect();
    // The reports' folders, which a WebAssembly program has to be given.
    let folders = match args[..] {
        ["--compare", before, reports] => vec![before, reports],
        _ => Vec::new(),
    };
    args.insert(0, "check");
    checker::run_on(runs, &args, &folders).map_err(|()| "the parity check failed".to_owned())
}

/// Writes a fingerprint of what the engine gives back for every battle to a file, and
/// with `--same-as`, fails if they differ from another run's. `--wasm` runs it as
/// WebAssembly.
pub fn fingerprint(args: &[&str]) -> Result<(), String> {
    let (runs, args) = Runs::from_args(args);
    let paths = in_repo(&args);
    let args: Vec<&str> = paths.iter().map(String::as_str).collect();
    let folders = match args[..] {
        [file] => vec![checker::folder_of(file)],
        [file, "--same-as", other] => vec![checker::folder_of(file), checker::folder_of(other)],
        _ => {
            return Err(
                "usage: cargo xtask parity fingerprint <file> [--same-as <file>] [--wasm]"
                    .to_owned(),
            );
        }
    };
    let folders: Vec<&str> = folders.iter().map(String::as_str).collect();
    checker::run_on(runs, &[&["fingerprint"], &args[..]].concat(), &folders)
        .map_err(|()| "the fingerprints weren't made, or differ".to_owned())
}

/// Arguments with each path made absolute, from the folder `cargo xtask` was run in,
/// since the program runs in the repo's root. Options are left alone.
fn in_repo(args: &[&str]) -> Vec<String> {
    args.iter()
        .map(|arg| {
            if arg.starts_with("--") {
                (*arg).to_owned()
            } else {
                std::path::absolute(arg)
                    .map_or_else(|_| (*arg).to_owned(), |p| p.display().to_string())
            }
        })
        .collect()
}

/// Shows one scenario, or a random battle such as `random/0279`, step by step: in the
/// terminal, or with `--html` as a page, which also updates the pages around it. `--step <n>`
/// shows one step in the terminal.
pub fn view(args: &[&str]) -> Result<(), String> {
    let (name, options) = args.split_first().ok_or("which scenario?")?;
    if options.len() > 1 && options.contains(&"--html") {
        return Err("--html shows every step, so it can't go with other options".to_owned());
    }
    trace(&[(*name).to_owned()])?;
    let base = repo().views().join(name);
    let path = |extension: &str| base.with_extension(extension).display().to_string();
    let failed = |()| "the parity viewer failed".to_owned();
    if *options == ["--html"] {
        let folder = repo().views().display().to_string();
        checker::run(&["pages", &folder, name]).map_err(failed)?;
        println!("{}", path("html"));
        Ok(())
    } else {
        checker::run(&["view", name, &path("trace.json"), &path("json")]).map_err(failed)?;
        checker::run(&[&["render", &path("json")], options].concat()).map_err(failed)
    }
}

/// Makes pages for the named scenarios and folders of them, and random battles such as
/// `random/0279`, or for every scenario if none is named. Then writes the
/// pages around them, and prints where the first one is.
pub fn views(names: &[&str]) -> Result<(), String> {
    let all = trace_battles(names)?;
    let folder = repo().views().display().to_string();
    let pages: Vec<&str> = all.iter().map(String::as_str).collect();
    checker::run(&[&["pages", &folder][..], &pages[..]].concat())
        .map_err(|()| "the parity viewer failed".to_owned())?;
    println!("{}", repo().views().join("index.html").display());
    Ok(())
}

/// Writes the views' data into a folder, as JSON, without drawing any pages. Names are
/// as for [`views`].
pub fn view_data(folder: &str, names: &[&str]) -> Result<(), String> {
    let all = trace_battles(names)?;
    let traces = repo().views().display().to_string();
    let folder = std::path::absolute(folder).map_err(|e| format!("{folder}: {e}"))?;
    let folder = folder.display().to_string();
    let battles: Vec<&str> = all.iter().map(String::as_str).collect();
    checker::run(&[&["data", &traces, &folder][..], &battles[..]].concat())
        .map_err(|()| "the parity viewer failed".to_owned())
}

/// Decides what the nightly run of `explore` tells GitHub, and writes it in a folder.
pub fn nightly_issue(args: &[&str]) -> Result<(), String> {
    checker::run(&[&["nightly-issue"], args].concat())
        .map_err(|()| "nothing was decided for GitHub".to_owned())
}

/// Makes a website from a folder of view data.
pub fn site(args: &[&str]) -> Result<(), String> {
    checker::run(&[&["site"], args].concat()).map_err(|()| "the site wasn't made".to_owned())
}

/// Traces the named battles, and gives their names in full.
fn trace_battles(names: &[&str]) -> Result<Vec<String>, String> {
    let all = battles(names)?;
    // On standard error, so that a path is all that goes to standard output.
    eprintln!("{} battles", all.len());
    trace(&all)?;
    Ok(all)
}

/// The full names of random battles, scenarios and folders of them. `all` is every
/// scenario, and so is naming nothing.
fn battles(names: &[&str]) -> Result<Vec<String>, String> {
    let (random, mut wanted): (Vec<&str>, Vec<&str>) =
        names.iter().partition(|name| name.starts_with("random/"));
    let every = names.is_empty() || wanted.contains(&"all");
    if every {
        wanted.clear();
    }
    let mut all: Vec<String> = random.iter().map(|name| (*name).to_owned()).collect();
    if every || !wanted.is_empty() {
        all.extend(
            scenarios(&wanted)?
                .iter()
                .map(|path| repo().scenario_name(path)),
        );
    }
    Ok(all)
}

/// Traces each named scenario or random battle on Showdown, into the views folder:
/// scenarios in one run of the harness, random battles in another.
fn trace(names: &[String]) -> Result<(), String> {
    let versions = showdown::versions_json()?;
    let (mut scenarios, mut random) = (Vec::new(), Vec::new());
    for name in names {
        let trace = repo()
            .views()
            .join(format!("{name}.trace.json"))
            .display()
            .to_string();
        if let Some(number) = name.strip_prefix("random/") {
            let battle = repo().random_battle(number);
            if !battle.exists() {
                return Err(format!(
                    "there's no random battle {number}: run `cargo xtask parity record`"
                ));
            }
            random.extend([battle.display().to_string(), trace]);
        } else {
            let (scenario, recording) = (repo().scenario(name), repo().recording(name));
            if !scenario.exists() {
                return Err(format!("there's no scenario {name}"));
            }
            if !recording.exists() {
                return Err(format!(
                    "{name} isn't recorded: run `cargo xtask parity record {name}`"
                ));
            }
            scenarios.extend([
                scenario.display().to_string(),
                recording.display().to_string(),
                trace,
            ]);
        }
    }
    for (command, files) in [("scenario", scenarios), ("random", random)] {
        if !files.is_empty() {
            let files: Vec<&str> = files.iter().map(String::as_str).collect();
            harness::node("view", &[&[command, &versions][..], &files[..]].concat())?;
        }
    }
    Ok(())
}

/// The files of the named scenarios, or of all of them. A folder's name means
/// everything in it.
pub(crate) fn scenarios(names: &[&str]) -> Result<Vec<PathBuf>, String> {
    let mut found = Vec::new();
    let mut folders = vec![repo().scenarios()];
    while let Some(folder) = folders.pop() {
        // Like the checker, treat a missing folder as having no scenarios.
        if !folder.exists() {
            continue;
        }
        let entries = fs::read_dir(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        for entry in entries {
            let path = entry.map_err(|e| e.to_string())?.path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == "json") {
                found.push(path);
            }
        }
    }
    found.sort();
    if names.is_empty() {
        return Ok(found);
    }
    let matches =
        |path: &Path, wanted: &str| Path::new(&repo().scenario_name(path)).starts_with(wanted);
    if let Some(unknown) = names.iter().find(|n| !found.iter().any(|p| matches(p, n))) {
        return Err(format!("there's no scenario {unknown}"));
    }
    found.retain(|path| names.iter().any(|name| matches(path, name)));
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_is_every_scenario_as_well_as_the_random_battles_named() {
        let every = battles(&[]).unwrap();
        assert!(every.len() > 1);
        assert_eq!(battles(&["all"]).unwrap(), every);
        // As CI does, when random battles differ from Showdown.
        let both = battles(&["all", "random/0007"]).unwrap();
        assert_eq!(both[0], "random/0007");
        assert_eq!(both[1..], every);
    }

    #[test]
    fn options_are_left_alone_and_everything_else_is_made_absolute() {
        let args = in_repo(&["--wasm", "prints.txt", "--same-as", "other.txt"]);
        assert_eq!(args[0], "--wasm");
        assert_eq!(args[2], "--same-as");
        let here = std::env::current_dir().unwrap();
        assert_eq!(args[1], here.join("prints.txt").display().to_string());
        // The value after an option is made absolute as well, which suits a file, as
        // `--same-as` takes. An option that took a plain value would need to be skipped.
        assert_eq!(args[3], here.join("other.txt").display().to_string());
    }

    #[test]
    fn only_what_is_named_is_viewed() {
        assert_eq!(battles(&["random/0007"]).unwrap(), ["random/0007"]);
        let attacks = battles(&["attack"]).unwrap();
        assert!(!attacks.is_empty() && attacks.iter().all(|name| name.starts_with("attack/")));
        assert!(battles(&["no-such-scenario"]).is_err());
    }
}
