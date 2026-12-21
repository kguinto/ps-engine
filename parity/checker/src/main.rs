//! Checks the engine against the recordings in the repo and the random battles
//! recorded in `.cache/`, and keeps the status page up to date. Run it with
//! `cargo xtask parity check`.
//!
//! `gate.rs` in the library decides whether it passes, and says what it reads and writes.
//! With `--compare`, which CI uses, it also writes a folder of reports.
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

use std::io::IsTerminal;
use std::path::Path;
use std::process::ExitCode;
use std::{env, thread};

use parity::battle_files::BattleFiles;
use parity::disk::{json_files, read_json, write_file};
use parity::exercised::Coverage;
use parity::gate::{self, Mode};
use parity::pages::{self, Contents, Entry};
use parity::site::{self, Addresses};
use parity::trace::Trace;
use parity::view::{self, About, View};

const USAGE: &str = "\
usage: parity check [--write | --compare <before folder> <reports folder>]
       parity view <scenario> <trace.json> <view.json>
       parity render <view.json> [--step <n>]
       parity pages <folder> <scenario>...
       parity data <traces folder> <folder> <scenario>...
       parity site main <data folder> <site folder>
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
        ["view", name, trace, output] => view(name, trace, output),
        ["render", input, ref options @ ..] => render(input, options),
        ["pages", folder, ref names @ ..] if !names.is_empty() => {
            write_pages(Path::new(folder), names)
        }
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

/// Checks everything, printing what it finds. `gate.rs` has the rules.
fn check(mode: &Mode<'_>) -> Result<(), String> {
    gate::run(&BattleFiles::find()?, mode, &mut |text| print!("{text}"))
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

/// Prints a saved view, or one step of it, in colour if it goes to a terminal.
fn render(input: &str, options: &[&str]) -> Result<(), String> {
    let view: View = read_json(Path::new(input))?;
    let step = match *options {
        [] => None,
        ["--step", n] => Some(n.parse().map_err(|_| format!("not a step: {n}"))?),
        _ => return Err(USAGE.to_owned()),
    };
    if step.is_some_and(|n| n >= view.steps.len()) {
        return Err(format!("there are only {} steps", view.steps.len()));
    }
    let color = std::io::stdout().is_terminal() && env::var_os("NO_COLOR").is_none();
    print!(
        "{}",
        view::text::text(&view, view::text::Options { step, color })
    );
    Ok(())
}

/// Saves the view of each named battle from its trace in `folder`, beside it, then writes
/// the pages for every view there.
fn write_pages(folder: &Path, names: &[&str]) -> Result<(), String> {
    each_view(folder, names, |name, view| {
        write_file(&folder.join(format!("{name}.json")), &to_json(view))
    })?;
    write_site(folder)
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

/// Writes the pages of every view in a folder, including views from earlier runs, and the
/// pages around them. A view made by an older version of the viewer can't be read, so it's
/// left out, with a note saying how to make it again.
fn write_site(folder: &Path) -> Result<(), String> {
    let coverage = Coverage::read(&BattleFiles::find()?.root)?;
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
    let battles: Vec<_> = views.iter().map(|view| Entry::new(view, true)).collect();
    let contents = Contents {
        battles: &battles,
        coverage: Some(&coverage),
        main: None,
    };
    for view in &views {
        pages::write_battle(folder, view, &contents)?;
    }
    pages::write(folder, &contents)
}
