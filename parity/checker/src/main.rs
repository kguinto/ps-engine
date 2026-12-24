//! Checks the engine against the recordings in the repo and the random battles
//! recorded in `.cache/`, and keeps the status page up to date. Run it with
//! `cargo xtask parity check`.
//!
//! `gate.rs` in the library decides whether it passes, and says what it reads and writes.
//! With `--compare`, which CI uses, it also writes a folder of reports.
//!
//! `fingerprint` writes a fingerprint of everything the engine gives back for each battle,
//! and can compare them with another run's, to show the engine gives the same results in
//! every process and on every machine. `fingerprint.rs` in the library says how.
//!
//! The other commands are for the parity viewer, and `cargo xtask parity` runs them:
//!
//! - `view` lays out one scenario or random battle, from a trace the harness made, and
//!   saves it as JSON. `render` prints a saved view in the terminal.
//! - `pages` lays out many battles at once, from traces in a folder, then draws the pages
//!   of every view there and the ones around them. `data` saves the same views as JSON in
//!   another folder, without drawing them.
//! - `site` makes the website CI publishes, from a folder `data` wrote, perhaps in
//!   another branch's CI. `site.rs` in the library says why that folder isn't trusted.

use std::env;
use std::io::IsTerminal;
use std::path::Path;
use std::process::ExitCode;

use parity::battle_files::BattleFiles;
use parity::coverage::Coverage;
use parity::disk::{json_files, read_json, write_file};
use parity::engine_events::Level;
use parity::fingerprint::Fingerprints;
use parity::gate::{self, Mode};
use parity::pages;
use parity::site::{self, Addresses};
use parity::threads;
use parity::trace::Trace;
use parity::view::{self, About, View};

const USAGE: &str = "\
usage: parity check [--write | --compare <before folder> <reports folder>]
       parity fingerprint <file> [--same-as <file>]
       parity view <scenario> <trace.json> <view.json>
       parity render <view.json> [--step <n>] [--changes log|player|all]
       parity pages <folder> <scenario>...
       parity data <traces folder> <folder> <scenario>...
       parity site main <data folder> <site folder> [<status.md>]
       parity site preview <data folder> <site folder> <comment.md> <its address>
                           <main site's address> [<main's data folder>]";

fn main() -> ExitCode {
    let args: Vec<_> = env::args().skip(1).collect();
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let result = match args[..] {
        ["check"] => check(&Mode::Check),
        ["check", "--write"] => check(&Mode::Write),
        ["check", "--compare", before, reports] => check(&Mode::Compare {
            before: Path::new(before),
            reports: Path::new(reports),
        }),
        ["fingerprint", file] => fingerprint(Path::new(file), None),
        ["fingerprint", file, "--same-as", other] => {
            fingerprint(Path::new(file), Some(Path::new(other)))
        }
        ["view", name, trace, output] => view(name, trace, output),
        ["render", input, ref options @ ..] => render(input, options),
        ["pages", folder, ref names @ ..] if !names.is_empty() => {
            write_pages(Path::new(folder), names)
        }
        ["data", traces, folder, ref names @ ..] if !names.is_empty() => {
            data(Path::new(traces), Path::new(folder), names)
        }
        ["site", "main", data, folder, ref status @ ..] if status.len() <= 1 => site::main(
            Path::new(data),
            Path::new(folder),
            status.first().map(Path::new),
        ),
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

/// Checks everything, printing what it finds. `gate.rs` has the rules.
fn check(mode: &Mode<'_>) -> Result<(), String> {
    gate::run(&BattleFiles::find()?, mode, &mut |text| print!("{text}"))
}

/// Writes a fingerprint of what the engine gives back for every battle, and compares
/// them with another run's, if one is given.
fn fingerprint(file: &Path, other: Option<&Path>) -> Result<(), String> {
    let prints = Fingerprints::of_every_battle(&BattleFiles::find()?)?;
    prints.write(file)?;
    println!("{} battles fingerprinted", prints.0.len());
    let Some(other) = other else {
        return Ok(());
    };
    let differences = prints.differences(&Fingerprints::read(other)?);
    if differences.is_empty() {
        println!("the same as {}", other.display());
        return Ok(());
    }
    Err(parity::fingerprint::describe(&differences, other))
}

/// Lays out a scenario, or a random battle such as `random/0279`, with its trace.
fn view(name: &str, trace: &str, output: &str) -> Result<(), String> {
    let view = make_view(&BattleFiles::find()?, name, Path::new(trace))?;
    write_file(Path::new(output), &to_json(&view))
}

/// Lays out a battle from its trace, with the checker's verdict.
fn make_view(files: &BattleFiles, name: &str, trace: &Path) -> Result<View, String> {
    let (scenario, recording) = files.load(name)?;
    let (outcome, engine) = files.check_traced(&scenario, &recording)?;
    let trace: Trace = read_json(trace)?;
    let about = About {
        name,
        outcome: &outcome,
        engine: &engine,
    };
    view::build(&about, &scenario, &recording, &trace).map_err(|why| format!("{name}: {why}"))
}

fn to_json(view: &View) -> String {
    serde_json::to_string(view).expect("a view can be written")
}

/// Prints a saved view, or one step of it, in color if it goes to a terminal.
fn render(input: &str, options: &[&str]) -> Result<(), String> {
    let view: View = read_json(Path::new(input))?;
    let mut step = None;
    let mut changes = Level::Player;
    let mut rest = options.iter();
    while let Some(option) = rest.next() {
        match (*option, rest.next()) {
            ("--step", Some(n)) => {
                step = Some(n.parse().map_err(|_| format!("not a step: {n}"))?);
            }
            ("--changes", Some(&"log")) => changes = Level::Log,
            ("--changes", Some(&"player")) => changes = Level::Player,
            ("--changes", Some(&"all")) => changes = Level::Internal,
            ("--changes", other) => {
                return Err(format!(
                    "--changes is log, player or all, not {}",
                    other.unwrap_or(&"nothing")
                ));
            }
            _ => return Err(USAGE.to_owned()),
        }
    }
    if step.is_some_and(|n| n >= view.steps.len()) {
        return Err(format!("there are only {} steps", view.steps.len()));
    }
    let color = std::io::stdout().is_terminal() && env::var_os("NO_COLOR").is_none();
    print!(
        "{}",
        view::text::text(
            &view,
            view::text::Options {
                step,
                color,
                changes,
            }
        )
    );
    Ok(())
}

/// Saves the view of each named battle from its trace in `folder`, beside it, then writes
/// the pages for every view there.
fn write_pages(folder: &Path, names: &[&str]) -> Result<(), String> {
    each_view(folder, names, |name, view| {
        write_file(&folder.join(format!("{name}.json")), &to_json(view))
    })?;
    write_local_site(folder)
}

/// Saves each named battle's view as JSON in `folder`, from its trace in `traces`.
/// `coverage.json` there has what the scenarios test. Nothing is drawn: `site` does
/// that, perhaps on another machine.
fn data(traces: &Path, folder: &Path, names: &[&str]) -> Result<(), String> {
    let coverage = Coverage::read(&BattleFiles::find()?.repo)?;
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
    threads::each(names, one).into_iter().collect()
}

/// Writes the pages of every view in a folder, including views from earlier runs, and the
/// pages around them. A view made by an older version of the viewer can't be read, so it's
/// left out, with a note saying how to make it again.
fn write_local_site(folder: &Path) -> Result<(), String> {
    let coverage = Coverage::read(&BattleFiles::find()?.repo)?;
    let mut views = Vec::new();
    for path in json_files(folder)? {
        if path.to_string_lossy().ends_with(".trace.json") {
            continue;
        }
        if let Ok(view) = read_json::<View>(&path) {
            views.push(view);
        } else {
            let name = path
                .strip_prefix(folder)
                .unwrap_or(&path)
                .with_extension("");
            let name = name.display();
            eprintln!(
                "left out, as an older viewer made it: {name}. Run \
                 `cargo xtask parity views {name}` to make it again"
            );
        }
    }
    let views: Vec<_> = views.iter().collect();
    pages::write_site(folder, &views, Some(&coverage), None)
}
