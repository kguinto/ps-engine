//! Checks the engine against the recordings in the repo and the random battles
//! recorded in `.cache/`, and keeps the status page up to date. Run it with
//! `cargo xtask parity check`.
//!
//! It fails if a scenario that matched no longer does, if a scenario has no
//! recording, or one made from an older version of it or on the wrong Showdown, if
//! a recording's scenario is gone, or if the status page is out of date. The random
//! battles are only checked if they've been recorded; otherwise their last numbers
//! are kept.
//!
//! With `--compare`, it also writes a Markdown table comparing the results with
//! another `status.json`, which CI posts on each pull request.
//!
//! `view` lays out one scenario or random battle for the parity viewer, from a trace
//! the harness made, and saves it as JSON. `render` draws a saved view for the
//! terminal or as a web page. `pages` makes pages for many battles at once, from
//! traces in a folder, then writes `index.html` there, listing every view in the
//! folder. `cargo xtask parity view` and `views` run them.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::fs;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{env, thread};

use parity::check::{self, Outcome};
use parity::recording::{Recording, Scenario};
use parity::report::{self, Random, Status};
use parity::trace::Trace;
use parity::view::{self, About, View};
use serde::Deserialize;
use sha2::{Digest, Sha256};

const USAGE: &str = "\
usage: parity check [--write | --compare <before.json> <comparison.md>]
       parity view <scenario> <trace.json> <view.json>
       parity render (text | html) <view.json> [--step <n>] [--all] [--out <file>]
       parity pages <folder> <scenario>...";

fn main() -> ExitCode {
    let args: Vec<_> = env::args().skip(1).collect();
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let result = match args[..] {
        ["check"] => run(false, None),
        ["check", "--write"] => run(true, None),
        ["check", "--compare", before, output] => run(false, Some((before, output))),
        ["view", name, trace, output] => view(name, trace, output),
        ["render", format, input, ref options @ ..] => render(format, input, options),
        ["pages", folder, ref names @ ..] if !names.is_empty() => pages(Path::new(folder), names),
        _ => Err(USAGE.to_owned()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

/// Where everything is.
struct Files {
    root: PathBuf,
    /// The Showdown commit for each patch.
    commits: BTreeMap<String, String>,
}

/// Checks everything. With `write`, updates the status page; otherwise it's an error
/// if the page is out of date.
///
/// With `compare`, it also writes how the status compares with the one in the
/// first file, as Markdown for a pull request, into the second. It's written even if
/// the check fails, so that a regression shows up there too. A missing first file
/// counts as an empty status.
fn run(write: bool, compare: Option<(&str, &str)>) -> Result<(), String> {
    let files = Files::find()?;
    let status_file = files.root.join("parity/status.json");
    let page_file = files.root.join("parity/status.md");
    let before: Status = if status_file.exists() {
        read_json(&status_file)?
    } else {
        Status::default()
    };

    let mut problems = Vec::new();
    let mut scenarios = BTreeMap::new();
    for path in files.scenarios()? {
        let name = files.name(&path);
        match files.check_scenario(&path) {
            Ok(outcome) => {
                if let check::Verdict::Mismatch(why) = &outcome.verdict {
                    println!("{name}: mismatch\n  {why}");
                }
                scenarios.insert(name, report::short(&outcome.verdict));
            }
            Err(why) => problems.push(format!("{name}: {why}")),
        }
    }
    // A recording left behind by a scenario that was renamed or deleted would never be
    // checked, and recording again doesn't remove it.
    for name in files.orphans()? {
        problems.push(format!(
            "parity/recordings/{name}.json has no scenario: delete it, or restore the scenario"
        ));
    }

    let random = if let Some(outcomes) = files.random()? {
        for (name, outcome) in &outcomes {
            if let check::Verdict::Mismatch(why) = &outcome.verdict {
                println!("random battle {name}: mismatch\n  {why}");
            }
        }
        let outcomes: Vec<_> = outcomes.into_iter().map(|(_, o)| o).collect();
        Random::new(&outcomes)
    } else {
        println!("the random battles weren't checked: run `cargo xtask parity record` first");
        before.random.clone()
    };

    let status = Status { scenarios, random };
    let page = status.to_markdown();
    print!("{}", page.split("\n## Scenarios").next().unwrap_or(&page));
    if let Some((base, output)) = compare {
        let base = Path::new(base);
        let base: Status = if base.exists() {
            read_json(base)?
        } else {
            Status::default()
        };
        write_file(Path::new(output), &status.comparison(&base))?;
    }
    for worse in status.worse_than(&before) {
        problems.push(format!("this used to match: {worse}"));
    }
    if !problems.is_empty() {
        return Err(problems.join("\n"));
    }
    let json = serde_json::to_string_pretty(&status).expect("the status can be written") + "\n";
    if write {
        write_file(&status_file, &json)?;
        write_file(&page_file, &page)
    } else if status != before || fs::read_to_string(&page_file).ok().as_ref() != Some(&page) {
        Err("parity/status.md is out of date: run `cargo xtask parity check --write`".to_owned())
    } else {
        Ok(())
    }
}

/// Lays out a scenario, or a random battle such as `random/0279`, with its trace.
fn view(name: &str, trace: &str, output: &str) -> Result<(), String> {
    let view = make_view(&Files::find()?, name, Path::new(trace))?;
    write_file(Path::new(output), &to_json(&view))
}

/// Lays out a battle from its trace, with the checker's verdict.
fn make_view(files: &Files, name: &str, trace: &Path) -> Result<View, String> {
    let (scenario, recording) = files.load(name)?;
    let outcome = files.check(&scenario, &recording)?;
    let trace: Trace = read_json(trace)?;
    let about = About {
        name,
        outcome: &outcome,
    };
    view::build(&about, &scenario, &recording, &trace).map_err(|why| format!("{name}: {why}"))
}

fn to_json(view: &View) -> String {
    serde_json::to_string(view).expect("a view can be written")
}

/// Draws a saved view. Text goes to the terminal, in colour if it is one.
fn render(format: &str, input: &str, options: &[&str]) -> Result<(), String> {
    let view: View = read_json(Path::new(input))?;
    let (mut step, mut all, mut output) = (None, false, None);
    let mut options = options.iter();
    while let Some(option) = options.next() {
        match *option {
            "--all" => all = true,
            "--step" => {
                let n = options.next().ok_or(USAGE)?;
                step = Some(n.parse().map_err(|_| format!("not a step: {n}"))?);
            }
            "--out" => output = Some(*options.next().ok_or(USAGE)?),
            _ => return Err(USAGE.to_owned()),
        }
    }
    if step.is_some_and(|n| n >= view.steps.len()) {
        return Err(format!("there are only {} steps", view.steps.len()));
    }
    let text = match format {
        "text" => {
            let color = output.is_none()
                && std::io::stdout().is_terminal()
                && env::var_os("NO_COLOR").is_none();
            view::text::text(&view, view::text::Options { step, color })
        }
        "html" => view::html::html(&view, view::html::Options { all }),
        _ => return Err(USAGE.to_owned()),
    };
    if let Some(file) = output {
        write_file(Path::new(file), &text)
    } else {
        print!("{text}");
        Ok(())
    }
}

/// Makes the page for each named battle from its trace in `folder`, saving its view
/// beside it, then writes the index. The battles are shared across threads.
fn pages(folder: &Path, names: &[&str]) -> Result<(), String> {
    let files = Files::find()?;
    let page = |name: &&str| -> Result<(), String> {
        let base = folder.join(name);
        let view = make_view(&files, name, &base.with_extension("trace.json"))?;
        write_file(&base.with_extension("json"), &to_json(&view))?;
        let html = view::html::html(&view, view::html::Options::default());
        write_file(&base.with_extension("html"), &html)
    };
    let threads = thread::available_parallelism().map_or(1, usize::from);
    let share = names.len().div_ceil(threads).max(1);
    thread::scope(|scope| {
        let workers: Vec<_> = names
            .chunks(share)
            .map(|names| scope.spawn(move || names.iter().try_for_each(page)))
            .collect();
        workers
            .into_iter()
            .try_for_each(|worker| worker.join().expect("a page panicked"))
    })?;
    index(folder)
}

/// Writes `index.html` in a folder of views, listing each one, including views from
/// earlier runs. One made by an older version of the viewer can't be read, so it's
/// left out, with a note saying how to make it again.
fn index(folder: &Path) -> Result<(), String> {
    let mut entries = Vec::new();
    for path in json_files(folder)? {
        if path.to_string_lossy().ends_with(".trace.json") {
            continue;
        }
        if let Ok(view) = read_json::<View>(&path) {
            entries.push(view::index::Entry::from(&view));
        } else {
            let name = path
                .strip_prefix(folder)
                .unwrap_or(&path)
                .with_extension("");
            let name = name.display();
            eprintln!(
                "left out of the index, as an older viewer made it: {name}. Run \
                 `cargo xtask parity views {name}` to make it again"
            );
        }
    }
    write_file(&folder.join("index.html"), &view::index::index(&entries))
}

/// A random battle, as the harness saves it.
#[derive(Deserialize)]
struct Battle {
    scenario: Scenario,
    recording: Recording,
}

impl Files {
    fn find() -> Result<Self, String> {
        #[derive(Deserialize)]
        struct Version {
            commit: String,
        }
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let text = read(&root.join("parity/versions.toml"))?;
        let commits: BTreeMap<String, Version> =
            toml::from_str(&text).map_err(|e| format!("versions.toml: {e}"))?;
        let commits = commits.into_iter().map(|(p, v)| (p, v.commit)).collect();
        Ok(Self { root, commits })
    }

    /// Every scenario in the repo, in order.
    fn scenarios(&self) -> Result<Vec<PathBuf>, String> {
        json_files(&self.root.join("parity/scenarios"))
    }

    /// Recordings whose scenario is gone, by the scenario's name.
    fn orphans(&self) -> Result<Vec<String>, String> {
        let recordings = self.root.join("parity/recordings");
        let scenarios = self.root.join("parity/scenarios");
        Ok(json_files(&recordings)?
            .into_iter()
            .filter_map(|path| path.strip_prefix(&recordings).ok().map(Path::to_path_buf))
            .filter(|name| !scenarios.join(name).exists())
            .map(|name| name.with_extension("").display().to_string())
            .collect())
    }

    /// `turn/leftovers-fastest-first` for `parity/scenarios/turn/leftovers-fastest-first.json`.
    fn name(&self, path: &Path) -> String {
        path.strip_prefix(self.root.join("parity/scenarios"))
            .unwrap_or(path)
            .with_extension("")
            .display()
            .to_string()
    }

    fn check_scenario(&self, path: &Path) -> Result<Outcome, String> {
        let (scenario, recording) = self.scenario(path)?;
        self.check(&scenario, &recording)
    }

    /// A scenario and its recording, which has to be up to date.
    fn scenario(&self, path: &Path) -> Result<(Scenario, Recording), String> {
        let text = read(path)?;
        let scenario: Scenario = parse_json(path, &text)?;
        let file = self
            .root
            .join("parity/recordings")
            .join(self.name(path) + ".json");
        if !file.exists() {
            return Err("not recorded yet: run `cargo xtask parity record`".to_owned());
        }
        let recording: Recording = read_json(&file)?;
        if recording.scenario != hash(&text) {
            return Err(
                "changed since it was recorded: run `cargo xtask parity record`".to_owned(),
            );
        }
        Ok((scenario, recording))
    }

    /// A scenario by name, or a random battle such as `random/0279`, with its
    /// recording.
    fn load(&self, name: &str) -> Result<(Scenario, Recording), String> {
        if let Some(number) = name.strip_prefix("random/") {
            let path = self
                .root
                .join(".cache/parity/random")
                .join(format!("{number}.json"));
            if !path.exists() {
                return Err(format!(
                    "there's no random battle {number}: run `cargo xtask parity record`"
                ));
            }
            let battle: Battle = read_json(&path)?;
            return Ok((battle.scenario, battle.recording));
        }
        let path = self
            .root
            .join("parity/scenarios")
            .join(format!("{name}.json"));
        if !path.exists() {
            return Err(format!("there's no scenario {name}"));
        }
        self.scenario(&path)
    }

    /// Every random battle, or `None` if they haven't been recorded.
    fn random(&self) -> Result<Option<Vec<(String, Outcome)>>, String> {
        let folder = self.root.join(".cache/parity/random");
        // Written last, so an interrupted recording isn't used.
        if !folder.join("done").exists() {
            return Ok(None);
        }
        let mut paths = list(&folder)?;
        paths.retain(|path| path.extension().is_some_and(|e| e == "json"));
        paths.sort();
        let check = |path: &PathBuf| {
            let battle: Battle = read_json(path)?;
            let name = path.file_stem().unwrap_or_default().to_string_lossy();
            let outcome = self.check(&battle.scenario, &battle.recording)?;
            Ok((name.into_owned(), outcome))
        };
        let threads = thread::available_parallelism().map_or(1, usize::from);
        let share = paths.len().div_ceil(threads).max(1);
        thread::scope(|scope| {
            let workers: Vec<_> = paths
                .chunks(share)
                .map(|paths| scope.spawn(move || paths.iter().map(check).collect::<Vec<_>>()))
                .collect();
            workers
                .into_iter()
                .flat_map(|worker| worker.join().expect("a check panicked"))
                .collect::<Result<Vec<_>, String>>()
                .map(Some)
        })
    }

    fn check(&self, scenario: &Scenario, recording: &Recording) -> Result<Outcome, String> {
        // A scenario the engine can't set up is for `check` to report.
        if let Ok(patch) = check::patch(scenario)
            && self.commits.get(&patch.to_string()) != Some(&recording.showdown)
        {
            return Err(format!(
                "recorded on a different Showdown than patch {patch} uses: run \
                 `cargo xtask parity record`"
            ));
        }
        Ok(check::check(scenario, recording))
    }
}

/// Every JSON file in a folder and the folders inside it, in order. A missing folder
/// has none.
fn json_files(top: &Path) -> Result<Vec<PathBuf>, String> {
    let mut found = Vec::new();
    let mut folders = vec![top.to_path_buf()];
    while let Some(folder) = folders.pop() {
        if !folder.exists() {
            continue;
        }
        for path in list(&folder)? {
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == "json") {
                found.push(path);
            }
        }
    }
    found.sort();
    Ok(found)
}

fn list(folder: &Path) -> Result<Vec<PathBuf>, String> {
    fs::read_dir(folder)
        .and_then(|entries| entries.map(|entry| Ok(entry?.path())).collect())
        .map_err(|e| format!("{}: {e}", folder.display()))
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, String> {
    parse_json(path, &read(path)?)
}

fn parse_json<T: serde::de::DeserializeOwned>(path: &Path, text: &str) -> Result<T, String> {
    serde_json::from_str(text).map_err(|e| format!("{}: {e}", path.display()))
}

fn write_file(path: &Path, text: &str) -> Result<(), String> {
    fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

fn hash(text: &str) -> String {
    let digest = Sha256::digest(text);
    digest.iter().fold(String::new(), |mut hex, byte| {
        write!(hex, "{byte:02x}").expect("writing to a string");
        hex
    })
}
