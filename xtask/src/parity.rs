//! Records scenarios on Showdown, and checks the engine against the recordings.
//!
//! Recording runs `parity/harness/src/record.ts` with the Showdown builds there
//! are. The random battles are split across one process per CPU core, each taking
//! every nth battle, so the files don't depend on how the work was shared. `check`
//! runs the `parity` crate's own program, built with the `parity` profile:
//! optimised, but still checking for overflow. It's a separate program so that the
//! other commands don't wait for the engine to compile.
//!
//! `view` traces a recording on Showdown with `parity/harness/src/view.ts`, has the
//! `parity` program lay it out, and shows it in the terminal or writes a page. Its
//! files go in `.cache/parity/views/`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;

use crate::{harness, root, showdown};

/// How many random battles there are. They're made from their numbers, so they don't
/// have to be kept in the repo.
const RANDOM_BATTLES: &str = "1000";

/// Records the named scenarios, or every scenario and the random battles.
pub fn record(names: &[&str]) -> Result<(), String> {
    let versions = showdown::versions_json()?;
    for scenario in scenarios(names)? {
        let name = name(&scenario);
        println!("{name}");
        let output = root().join("parity/recordings").join(name + ".json");
        let (from, to) = (scenario.display().to_string(), output.display().to_string());
        harness::node("record", &["scenario", &versions, &from, &to])?;
    }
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
    }
    Ok(())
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
/// terminal, or with `--html` as a page. `--all` and `--step <n>` are passed on.
pub fn view(args: &[&str]) -> Result<(), String> {
    let (name, options) = args.split_first().ok_or("which scenario?")?;
    let html = options.contains(&"--html");
    let options: Vec<_> = options.iter().copied().filter(|o| *o != "--html").collect();
    let versions = showdown::versions_json()?;
    let base = root().join(".cache/parity/views").join(name);
    let views = base.parent().unwrap_or(&base);
    fs::create_dir_all(views).map_err(|e| format!("{}: {e}", views.display()))?;
    let path = |extension: &str| base.with_extension(extension).display().to_string();
    let (trace, data, page) = (path("trace.json"), path("json"), path("html"));
    let exists = |file: PathBuf, what: &str| {
        if file.exists() {
            Ok(file.display().to_string())
        } else {
            Err(format!("there's no {what} {name}"))
        }
    };
    if let Some(number) = name.strip_prefix("random/") {
        let file = root()
            .join(".cache/parity/random")
            .join(format!("{number}.json"));
        let battle = exists(file, "recorded random battle")?;
        harness::node("view", &["random", &versions, &battle, &trace])?;
    } else {
        let scenario = exists(folder().join(format!("{name}.json")), "scenario")?;
        let recording = root()
            .join("parity/recordings")
            .join(format!("{name}.json"));
        let recording = exists(recording, "recording of")?;
        harness::node(
            "view",
            &["scenario", &versions, &scenario, &recording, &trace],
        )?;
    }
    let failed = |()| "the parity viewer failed".to_owned();
    program(&["view", name, &trace, &data]).map_err(failed)?;
    if html {
        program(&[&["render", "html", &data, "--out", &page], &options[..]].concat())
            .map_err(failed)?;
        println!("{page}");
        Ok(())
    } else {
        program(&[&["render", "text", &data], &options[..]].concat()).map_err(failed)
    }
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
