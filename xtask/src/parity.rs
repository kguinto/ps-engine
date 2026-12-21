//! Records scenarios on Showdown, and checks the engine against the recordings.
//!
//! Recording runs `parity/harness/src/record.ts` with the Showdown builds there
//! are. Scenarios are shared between one process per CPU core, as each one finishes its
//! last. The random battles are split across as many, each taking
//! every nth battle, so the files don't depend on how the work was shared. `check`
//! runs the `parity` crate's own program, built with the `parity` profile:
//! optimised, but still checking for overflow. It's a separate program so that the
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

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use crate::{coverage, harness, root, showdown};

/// How many random battles there are. They're made from their numbers, so they don't
/// have to be kept in the repo.
const RANDOM_BATTLES: &str = "1000";

/// Records the named scenarios, or every scenario and the random battles, and then
/// measures what they all exercise.
pub fn record(names: &[&str]) -> Result<(), String> {
    let versions = showdown::versions_json()?;
    record_scenarios(&versions, &scenarios(names)?)?;
    if names.is_empty() {
        println!("{RANDOM_BATTLES} random battles");
        let folder = root().join(".cache/parity/random");
        if folder.exists() {
            fs::remove_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        }
        let to = folder.display().to_string();
        let parts = thread::available_parallelism().map_or(1, usize::from);
        let record = &|part: usize| {
            let (part, parts) = (part.to_string(), parts.to_string());
            harness::node(
                "record",
                &["random", &versions, RANDOM_BATTLES, &to, &part, &parts],
            )
        };
        thread::scope(|scope| {
            let workers: Vec<_> = (0..parts)
                .map(|part| scope.spawn(move || record(part)))
                .collect();
            workers
                .into_iter()
                .try_for_each(|worker| worker.join().expect("a recording panicked"))
        })?;
        fs::write(folder.join("done"), "").map_err(|e| format!("{to}: {e}"))?;
        coverage::write()?;
    } else {
        println!("to update parity/exercised.json too, run `cargo xtask parity coverage`");
    }
    Ok(())
}

/// Records scenarios, sharing them between one process per CPU core. If some fail, the rest
/// are still recorded.
fn record_scenarios(versions: &str, scenarios: &[PathBuf]) -> Result<(), String> {
    println!("{} scenarios", scenarios.len());
    let next = AtomicUsize::new(0);
    let work = || {
        let mut failed = Vec::new();
        while let Some(scenario) = scenarios.get(next.fetch_add(1, Ordering::Relaxed)) {
            let name = name(scenario);
            let output = root()
                .join("parity/recordings")
                .join(format!("{name}.json"));
            let (from, to) = (scenario.display().to_string(), output.display().to_string());
            if harness::node("record", &["scenario", versions, &from, &to]).is_err() {
                failed.push(name);
            }
        }
        failed
    };
    let mut failed: Vec<_> = thread::scope(|scope| {
        let threads = thread::available_parallelism().map_or(1, usize::from);
        let workers: Vec<_> = (0..threads).map(|_| scope.spawn(work)).collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().expect("a recording panicked"))
            .collect()
    });
    failed.sort();
    if failed.is_empty() {
        Ok(())
    } else {
        Err(format!("couldn't record {}", failed.join(", ")))
    }
}

/// Writes the scenarios that come from templates.
pub fn generate() -> Result<(), String> {
    let versions = showdown::versions_json()?;
    let data = coverage::game_data()?.display().to_string();
    harness::node(
        "generate",
        &[&versions, &data, &folder().display().to_string()],
    )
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
/// have to wait for the engine to compile.
pub fn check(args: &[&str]) -> Result<(), String> {
    program(&[&["check"], args].concat()).map_err(|()| "the parity check failed".to_owned())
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
    let base = views_folder().join(name);
    let path = |extension: &str| base.with_extension(extension).display().to_string();
    let failed = |()| "the parity viewer failed".to_owned();
    if *options == ["--html"] {
        let folder = views_folder().display().to_string();
        program(&["pages", &folder, name]).map_err(failed)?;
        println!("{}", path("html"));
        Ok(())
    } else {
        program(&["view", name, &path("trace.json"), &path("json")]).map_err(failed)?;
        program(&[&["render", &path("json")], options].concat()).map_err(failed)
    }
}

/// Makes pages for the named scenarios and folders of them, and random battles such as
/// `random/0279`, or for every scenario if none is named. Then writes the
/// pages around them, and prints where the first one is.
pub fn views(names: &[&str]) -> Result<(), String> {
    let all = trace_battles(names)?;
    let folder = views_folder().display().to_string();
    let pages: Vec<&str> = all.iter().map(String::as_str).collect();
    program(&[&["pages", &folder][..], &pages[..]].concat())
        .map_err(|()| "the parity viewer failed".to_owned())?;
    println!("{}", views_folder().join("index.html").display());
    Ok(())
}

/// Writes the views' data into a folder, as JSON, without drawing any pages. Names are
/// as for [`views`].
pub fn view_data(folder: &str, names: &[&str]) -> Result<(), String> {
    let all = trace_battles(names)?;
    let traces = views_folder().display().to_string();
    let folder = std::path::absolute(folder).map_err(|e| format!("{folder}: {e}"))?;
    let folder = folder.display().to_string();
    let battles: Vec<&str> = all.iter().map(String::as_str).collect();
    program(&[&["data", &traces, &folder][..], &battles[..]].concat())
        .map_err(|()| "the parity viewer failed".to_owned())
}

/// Makes a website from a folder of view data.
pub fn site(args: &[&str]) -> Result<(), String> {
    program(&[&["site"], args].concat()).map_err(|()| "the site wasn't made".to_owned())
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
        all.extend(scenarios(&wanted)?.iter().map(|path| name(path)));
    }
    Ok(all)
}

/// Where views go.
fn views_folder() -> PathBuf {
    root().join(".cache/parity/views")
}

/// Traces each named scenario or random battle on Showdown, into the views folder:
/// scenarios in one run of the harness, random battles in another.
fn trace(names: &[String]) -> Result<(), String> {
    let versions = showdown::versions_json()?;
    let (mut scenarios, mut random) = (Vec::new(), Vec::new());
    for name in names {
        let trace = views_folder()
            .join(format!("{name}.trace.json"))
            .display()
            .to_string();
        if let Some(number) = name.strip_prefix("random/") {
            let battle = root()
                .join(".cache/parity/random")
                .join(format!("{number}.json"));
            if !battle.exists() {
                return Err(format!(
                    "there's no random battle {number}: run `cargo xtask parity record`"
                ));
            }
            random.extend([battle.display().to_string(), trace]);
        } else {
            let scenario = folder().join(format!("{name}.json"));
            let recording = root()
                .join("parity/recordings")
                .join(format!("{name}.json"));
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

/// Runs the `parity` crate's program, built with the `parity` profile.
fn program(args: &[&str]) -> Result<(), ()> {
    let status = Command::new("cargo")
        .args(["run", "--quiet", "--locked"])
        .args(["--profile=parity", "--package=parity", "--"])
        .args(args)
        .current_dir(root())
        .status()
        .map_err(|e| eprintln!("couldn't run cargo: {e}"))?;
    if status.success() { Ok(()) } else { Err(()) }
}

fn folder() -> PathBuf {
    root().join("parity/scenarios")
}

/// `turn/leftovers-fastest-first` for `parity/scenarios/turn/leftovers-fastest-first.json`.
fn name(path: &Path) -> String {
    let name = path.strip_prefix(folder()).unwrap_or(path);
    name.with_extension("").display().to_string()
}

/// The files of the named scenarios, or of all of them. A folder's name means
/// everything in it.
fn scenarios(names: &[&str]) -> Result<Vec<PathBuf>, String> {
    let mut found = Vec::new();
    let mut folders = vec![folder()];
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
    let matches = |path: &Path, wanted: &str| Path::new(&name(path)).starts_with(wanted);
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
    fn only_what_is_named_is_viewed() {
        assert_eq!(battles(&["random/0007"]).unwrap(), ["random/0007"]);
        let attacks = battles(&["attack"]).unwrap();
        assert!(!attacks.is_empty() && attacks.iter().all(|name| name.starts_with("attack/")));
        assert!(battles(&["no-such-scenario"]).is_err());
    }
}
