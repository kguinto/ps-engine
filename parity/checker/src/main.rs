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
//! With `--compare`, which CI uses, it also writes a folder of reports:
//! `comparison.md`, comparing the results, and what the scenarios test, with another
//! `status.json` and `exercised.json`, for each pull request; `mismatches.md`, what
//! differs, if anything does; and `random.txt`, the mismatching random battles worth
//! viewing, one name on each line.
//!
//! The other commands are for the parity viewer, and `cargo xtask parity` runs them:
//!
//! - `view` lays out one scenario or random battle, from a trace the harness made, and
//!   saves it as JSON. `render` draws a saved view for the terminal or as a web page.
//! - `pages` makes pages for many battles at once, from traces in a folder, then writes
//!   `index.html` there, listing every view in the folder, and `coverage.html`. `data`
//!   saves the same views as JSON in another folder, without drawing them.
//! - `site` makes the website CI publishes, from a folder `data` wrote, perhaps in
//!   another branch's CI. `site.rs` in the library says why that folder isn't trusted.

use std::collections::BTreeMap;
use std::io::IsTerminal;
use std::path::Path;
use std::process::ExitCode;
use std::{env, fs, thread};

use parity::battle_files::BattleFiles;
use parity::check;
use parity::coverage_page;
use parity::disk::{json_files, read_json, write_file};
use parity::exercised::{Coverage, Exercised};
use parity::job_summary::{self, Mismatch};
use parity::report::{self, Random, Status};
use parity::site::{self, Addresses};
use parity::trace::Trace;
use parity::view::{self, About, View};

const USAGE: &str = "\
usage: parity check [--write | --compare <before folder> <reports folder>]
       parity view <scenario> <trace.json> <view.json>
       parity render (text | html) <view.json> [--step <n>] [--all] [--out <file>]
       parity pages <folder> <scenario>...
       parity data <traces folder> <folder> <scenario>...
       parity site main <data folder> <site folder>
       parity site preview <data folder> <site folder> <comment.md> <its address>
                           <main site's address> [<main's data folder>]";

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
        ["data", traces, folder, ref names @ ..] if !names.is_empty() => {
            data(Path::new(traces), Path::new(folder), names)
        }
        ["site", "main", data, folder] => site::main(Path::new(data), Path::new(folder)),
        [
            "site",
            "preview",
            data,
            folder,
            comment,
            preview,
            main,
            ref main_data @ ..,
        ] if main_data.len() <= 1 => site::preview(
            Path::new(data),
            main_data.first().map(Path::new),
            Path::new(folder),
            Addresses { preview, main },
        )
        .and_then(|text| write_file(Path::new(comment), &text)),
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

/// Checks everything. With `write`, updates the status page; otherwise it's an error
/// if the page is out of date.
///
/// With `compare`, it also writes reports into the second folder: how the status and what
/// the scenarios test compare with the files in the first, what differs, and which
/// random battles to view. They're written even if the check fails, so that a regression
/// shows up there too. A missing file counts as an empty one.
fn run(write: bool, compare: Option<(&str, &str)>) -> Result<(), String> {
    let files = BattleFiles::find()?;
    let status_file = files.root.join("parity/status.json");
    let page_file = files.root.join("parity/status.md");
    let before: Status = read_or_empty(&status_file)?;

    let mut problems = Vec::new();
    let (mut mismatches, mut random_mismatches) = (Vec::new(), Vec::new());
    let mut scenarios = BTreeMap::new();
    for path in files.scenarios()? {
        let name = files.name(&path);
        match files.check_scenario(&path) {
            Ok(outcome) => {
                if let check::Verdict::Mismatch(why) = &outcome.verdict {
                    println!("{name}: mismatch\n  {why}");
                    mismatches.push(Mismatch::new(&name, why));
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
                random_mismatches.push(Mismatch::new(&format!("random/{name}"), why));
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
    if let Some((base, reports)) = compare {
        let reports = Path::new(reports);
        let base = Path::new(base);
        let base_status: Status = read_or_empty(&base.join("status.json"))?;
        // It's written by the base's code, which may write it in another form.
        let base_exercised: Exercised =
            read_or_empty(&base.join("exercised.json")).unwrap_or_else(|why| {
                println!("what the scenarios tested before can't be compared with: {why}");
                Exercised::default()
            });
        let exercised: Exercised = read_or_empty(&files.root.join("parity/exercised.json"))?;
        let comparison = format!(
            "{}\n{}",
            status.comparison(&base_status),
            exercised.comparison(&base_exercised)
        );
        write_file(&reports.join("comparison.md"), &comparison)?;
        let random = job_summary::one_of_each_kind(&random_mismatches);
        let names: Vec<_> = random.iter().map(|m| m.name.as_str()).collect();
        write_file(&reports.join("random.txt"), &names.join("\n"))?;
        let total = mismatches.len() + random_mismatches.len();
        let shown: Vec<_> = mismatches.iter().chain(random).collect();
        if let Some(text) = job_summary::summary(&shown, total) {
            write_file(&reports.join("mismatches.md"), &text)?;
        }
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

/// Reads a JSON file, or gives an empty value if there isn't one.
fn read_or_empty<T: Default + serde::de::DeserializeOwned>(path: &Path) -> Result<T, String> {
    if path.exists() {
        read_json(path)
    } else {
        Ok(T::default())
    }
}

/// Lays out a scenario, or a random battle such as `random/0279`, with its trace.
fn view(name: &str, trace: &str, output: &str) -> Result<(), String> {
    let view = make_view(&BattleFiles::find()?, name, Path::new(trace))?;
    write_file(Path::new(output), &to_json(&view))
}

/// Lays out a battle from its trace, with the checker's verdict.
fn make_view(files: &BattleFiles, name: &str, trace: &Path) -> Result<View, String> {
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
        "html" => {
            let coverage = Coverage::read(&BattleFiles::find()?.root)?;
            let effects = coverage.exercised.effects_in(&view.name);
            view::html::html(&view, &effects, view::html::Options { all })
        }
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
/// beside it, then writes the index.
fn pages(folder: &Path, names: &[&str]) -> Result<(), String> {
    let coverage = Coverage::read(&BattleFiles::find()?.root)?;
    each_view(folder, names, |name, view| {
        let base = folder.join(name);
        write_file(&base.with_extension("json"), &to_json(view))?;
        let html = view::html::html(
            view,
            &coverage.exercised.effects_in(name),
            view::html::Options::default(),
        );
        write_file(&base.with_extension("html"), &html)
    })?;
    index(folder, &coverage)
}

/// Saves each named battle's view as JSON in `folder`, from its trace in `traces`.
/// `coverage.json` there has what the scenarios test. Nothing is drawn: `site` does
/// that, perhaps on another machine.
fn data(traces: &Path, folder: &Path, names: &[&str]) -> Result<(), String> {
    let coverage = Coverage::read(&BattleFiles::find()?.root)?;
    let json = serde_json::to_string(&coverage).expect("coverage can be written");
    write_file(&folder.join("coverage.json"), &json)?;
    each_view(traces, names, |name, view| {
        write_file(&folder.join(format!("{name}.json")), &to_json(view))
    })
}

/// Lays out each named battle from its trace in `traces`, and does something with it.
/// The battles are shared across threads.
fn each_view(
    traces: &Path,
    names: &[&str],
    then: impl Fn(&str, &View) -> Result<(), String> + Sync,
) -> Result<(), String> {
    let files = BattleFiles::find()?;
    let one = |name: &&str| -> Result<(), String> {
        let trace = traces.join(format!("{name}.trace.json"));
        then(name, &make_view(&files, name, &trace)?)
    };
    let threads = thread::available_parallelism().map_or(1, usize::from);
    let share = names.len().div_ceil(threads).max(1);
    thread::scope(|scope| {
        let workers: Vec<_> = names
            .chunks(share)
            .map(|names| scope.spawn(|| names.iter().try_for_each(one)))
            .collect();
        workers
            .into_iter()
            .try_for_each(|worker| worker.join().expect("a view panicked"))
    })
}

/// Writes the coverage page and `index.html` in a folder of views. The index lists each
/// one, including views from earlier runs. One made by an older version of the viewer
/// can't be read, so it's left out, with a note saying how to make it again.
fn index(folder: &Path, coverage: &Coverage) -> Result<(), String> {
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
    let page = coverage_page::page(coverage, &|name| {
        let known = entries.iter().any(|entry| entry.name == name);
        known.then(|| format!("{name}.html"))
    });
    write_file(&folder.join(coverage_page::FILE), &page)?;
    write_file(
        &folder.join("index.html"),
        &view::index::index(&entries, None, Some(&coverage.exercised)),
    )
}
