//! Development commands, run as `cargo xtask <command>`.

mod change_report;
mod checker;
mod code_hashes;
mod coverage;
mod explore;
mod harness;
mod make_legal;
mod older_patches;
mod parity;
mod showdown;
mod showdown_changes;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use parity_files::Repo;

const USAGE: &str = "\
usage: cargo xtask <command>

  showdown fetch [<patch>... | all]   download and build Showdown for game patches
                                      (the newest one if none is named)
  showdown path [<patch>]             print where a patch's build is
  harness check [<count>]             record random battles on every Showdown that's
                                      built, and check that they play back the same

  parity record [<scenario>...]       record scenarios on Showdown, or all of them and
                                      the random battles, and what scenarios test, then
                                      check Showdown's code as showdown-changes does
  parity find-seed <scenario>...      find a seed that gives a scenario what it expects
  parity coverage                     update exercised.json: which effects' code the
                                      scenarios run on Showdown; verified.json, the same
                                      from the scenarios that match, in .cache/parity/status/;
                                      and the engine's list of effects that have code
  parity explore <count> [--from <number>] [--minutes <n>]
                                      play new random battles, numbered from 1001 or
                                      <number>, on Showdown and the engine, stopping
                                      early if the minutes run out, and group those
                                      that differ by their first difference, in
                                      .cache/parity/explore/report.md and report.json
  parity keep <number> <scenario>     save a battle `explore` played as a scenario, to
                                      cut down by hand
  parity nightly-issue <report.json> <open issues.json> <folder> <date> <repo's address>
                       <run's id> <commit>
                                      decide what the nightly run of `explore` tells
                                      GitHub: a new issue, a comment on an open one from
                                      `gh issue list --json number,body`, or nothing;
                                      write its text and the step's outputs in <folder>
  parity make-legal [--dry-run] [--seed <n>] [--hints <folder>] [<scenario>...]
                                      rewrite scenarios, or all of them, so that both
                                      teams are legal, where one plays the same way,
                                      still runs the same code and matches the engine;
                                      list the rest and why, in
                                      .cache/parity/legal-teams/report.md; --dry-run only
                                      writes the report; --hints takes rewrites written
                                      by hand from <folder>, one per scenario
  parity showdown-changes [<folder>]  check that the code of Showdown's that a battle can
                                      reach is as parity/showdown-code.txt says it was
                                      checked, in the newest patch's build or the one in
                                      <folder> (with the newest patch's regulation),
                                      and show what changed
  parity showdown-changes --write [<effect>...]
                                      write that file from the newest patch's build, for
                                      every function or only those of the effects or
                                      classes named, such as engine:battle
  parity showdown-changes --older     list how that code differs between each older
                                      patch's build and the newest's, for telling a
                                      change to the game from a fix to Showdown, into
                                      .cache/parity/older-patch-changes/; never fails
                                      on a difference
  parity pairs                        count which effects are asked about one event
                                      together, into .cache/parity/pairs.json
  parity check [--write]              check the engine against the recordings; --write
                                      updates status.md and status.json, in
                                      .cache/parity/status/
  parity check --compare <before> <folder>
                                      and write reports for CI: how it compares with
                                      the status.json, exercised.json and verified.json
                                      in the folder <before>, what differs from
                                      Showdown, and random battles to view
  parity check ... --wasm             the same, as WebAssembly, with Wasmtime
  parity fingerprint <file> [--same-as <file>] [--wasm]
                                      write a fingerprint of everything the engine
                                      gives back for each battle; --same-as fails if
                                      they differ from another run's
  parity view <scenario> [--html | --step <n>] [--changes log|player|all]
                                      show a scenario, or a random battle such as
                                      random/0279, step by step; --html writes a page
                                      in .cache/parity/views/; --changes picks which
                                      of the engine's changes to show: those in the log,
                                      those its player sees too (the default), or all
  parity views [<scenario>...]        write pages for scenarios, folders of them or
                                      random battles (every scenario if none is
                                      named), and for every effect
  parity views --data <folder> [all] [<scenario>...]
                                      write only the views' data, as JSON, for `site`;
                                      `all` is every scenario, to name random battles
                                      as well
  parity site main <data> <folder> [<status.md>]
                                      make the website for main from a folder of data,
                                      with the status page from the same run
  parity site preview <data> <folder> <comment.md> <its address> <main's address>
                      [<main's data>]
                                      make a pull request's website, with only what
                                      differs from main, and the comment for it";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args.as_slice() {
        ["showdown", "fetch", patches @ ..] => showdown::fetch(patches),
        ["showdown", "path"] => showdown::print_path(None),
        ["showdown", "path", patch] => showdown::print_path(Some(patch)),
        ["harness", "check"] => harness::check("100"),
        ["harness", "check", count] => harness::check(count),
        ["parity", "record", scenarios @ ..] => parity::record(scenarios),
        ["parity", "find-seed", first, rest @ ..] => parity::find_seed(&[&[*first], rest].concat()),
        ["parity", "coverage"] => coverage::write(),
        ["parity", "explore", args @ ..] => explore::explore(args),
        ["parity", "keep", number, name] => explore::keep(number, name),
        ["parity", "nightly-issue", args @ ..] => parity::nightly_issue(args),
        ["parity", "make-legal", args @ ..] => make_legal::run(args),
        ["parity", "pairs"] => parity::pairs(),
        ["parity", "showdown-changes", "--write", effects @ ..] => showdown_changes::write(effects),
        ["parity", "showdown-changes", "--older"] => older_patches::compare(),
        ["parity", "showdown-changes"] => showdown_changes::check(None),
        ["parity", "showdown-changes", folder] => showdown_changes::check(Some(folder)),
        ["parity", "check", args @ ..] => parity::check(args),
        ["parity", "fingerprint", args @ ..] => parity::fingerprint(args),
        ["parity", "view", args @ ..] => parity::view(args),
        ["parity", "views", "--data", folder, names @ ..] => parity::view_data(folder, names),
        ["parity", "views", names @ ..] => parity::views(names),
        ["parity", "site", args @ ..] => parity::site(args),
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

/// Where parity's files are.
fn repo() -> Repo {
    Repo::at(&root())
}

/// The root of the repo.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask is in the repo")
        .to_owned()
}
