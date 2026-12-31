//! Rewrites scenarios so that both teams are legal, for `cargo xtask parity make-legal`.
//!
//! Each scenario goes through three programs, which pass it on as a file in
//! `.cache/parity/legal-teams/rewrites/` (`Rewrite` in `parity/harness/src/legal-search.ts` is its form):
//!
//! 1. `parity/harness/src/make-legal.ts` looks for legal teams that play the battle the same way.
//! 2. `parity/harness/src/kept-code.ts` picks the first that still runs all the code of
//!    Showdown's that the scenario did, and records it.
//! 3. The `parity` program plays that on the engine.
//!
//! Only a rewrite that gets through all three replaces its scenario and recording. Any other
//! scenario is left alone, and `report.md` lists it with the reason. A dry run stops there, so
//! nothing in the repo changes.
//!
//! The harness programs run in one process per core, each taking every nth scenario. Looking for
//! rewrites of every scenario takes a while, so name some, or a folder, to try it.
//!
//! With `--hints <folder>`, a scenario that has a hint there, a rewrite written by hand
//! (`parity/harness/src/hand-rewrite.ts` says what one is), goes through the same programs with
//! that in place of a search. Each hint has to be for a scenario being run. The report lists the
//! kept ones under their own heading, with what to read to tell that each still tests the same
//! thing.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::parity::{cores, in_parts, scenarios};
use crate::{checker, coverage, harness, repo, root, showdown};

const USAGE: &str = "usage: cargo xtask parity make-legal [--dry-run] [--seed <n>] [--hints <folder>] \
                     [<scenario>...]";

/// What was asked for.
#[derive(Debug, PartialEq, Eq)]
struct Run<'a> {
    dry: bool,
    /// Decides which Pokémon fill the teams.
    seed: u32,
    /// The folder of rewrites written by hand.
    hints: Option<&'a str>,
    names: Vec<&'a str>,
}

impl<'a> Run<'a> {
    fn from_args(args: &[&'a str]) -> Result<Self, String> {
        let mut run = Self {
            dry: false,
            seed: 0,
            hints: None,
            names: Vec::new(),
        };
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            match *arg {
                "--dry-run" => run.dry = true,
                "--seed" => {
                    run.seed = args.next().and_then(|n| n.parse().ok()).ok_or(USAGE)?;
                }
                "--hints" => run.hints = Some(*args.next().ok_or(USAGE)?),
                option if option.starts_with("--") => return Err(USAGE.to_owned()),
                name => run.names.push(name),
            }
        }
        Ok(run)
    }
}

/// How far a scenario got.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Rewrite {
    /// The text of its new files.
    Made {
        text: String,
        recording_text: String,
        /// What to look at when reading it.
        notes: Vec<String>,
        /// For a rewrite written by hand, what the report says of it.
        #[serde(default)]
        hand: Option<Hand>,
    },
    /// Why there are none.
    Not { reason: String, detail: String },
}

/// What the report says of a rewrite written by hand (`HandReport` in
/// `parity/harness/src/hand-rewrite.ts`).
#[derive(Debug, Deserialize)]
struct Hand {
    /// Why its turns had to change.
    why: String,
    subjects: Subjects,
    about: Changed,
    expect: Changed,
    /// How many turns the scenario had, and the rewrite has.
    turns: (u32, u32),
}

/// A scenario's subjects, with how much of their code it ran, all of which its rewrite runs too.
#[derive(Debug, Deserialize)]
struct Subjects {
    names: Vec<String>,
    blocks: u32,
    answers: u32,
}

/// The lines a rewrite took away and put in.
#[derive(Debug, Deserialize)]
struct Changed {
    removed: Vec<String>,
    added: Vec<String>,
}

/// Why a scenario that needs nothing has no rewrite, in the harness's words.
const ALREADY_LEGAL: &str = "already legal";

/// The heading of rewrites written by hand.
const BY_HAND: &str = "rewritten by hand";

/// Rewrites the named scenarios, or all of them.
pub fn run(args: &[&str]) -> Result<(), String> {
    let run = Run::from_args(args)?;
    let repo = repo();
    let folder = repo.legal_teams();
    if folder.exists() {
        fs::remove_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    }
    let names: Vec<String> = scenarios(&run.names)?
        .iter()
        .map(|file| repo.scenario_name(file))
        .collect();
    println!("{} scenarios", names.len());
    let hints = run
        .hints
        .map(|hints| hints_for(hints, &names))
        .transpose()?;
    let (rewrites, made) = (folder.join("rewrites"), folder.join("made"));
    find(&names, &rewrites, run.seed, hints.as_deref())?;

    // The checker reads battles, so it's given only the scenarios that have one.
    let mut all = BTreeMap::new();
    for name in names {
        let file = rewrites.join(format!("{name}.json"));
        let text = read(&file)?;
        let rewrite: Rewrite =
            serde_json::from_str(&text).map_err(|e| format!("{}: {e}", file.display()))?;
        if matches!(rewrite, Rewrite::Made { .. }) {
            write(&made.join(format!("{name}.json")), &text)?;
        }
        all.insert(name, rewrite);
    }
    let verdicts = folder.join("verdicts.json");
    let paths = [&made, &verdicts].map(|path| path.display().to_string());
    checker::run(&["verdicts", &paths[0], &paths[1]])
        .map_err(|()| "the rewrites couldn't be checked".to_owned())?;
    let verdicts: BTreeMap<String, Option<String>> =
        serde_json::from_str(&read(&verdicts)?).map_err(|e| e.to_string())?;
    for (name, verdict) in verdicts {
        if let Some(verdict) = verdict {
            all.insert(
                name,
                Rewrite::Not {
                    reason: "the engine doesn't match its rewrite".to_owned(),
                    detail: verdict,
                },
            );
        }
    }

    let report = folder.join("report.md");
    write(&report, &describe(&all))?;
    print!("{}", summary(&all));
    println!("{}", report.display());
    if !run.dry {
        for (name, rewrite) in &all {
            if let Rewrite::Made {
                text,
                recording_text,
                ..
            } = rewrite
            {
                write(&repo.scenario(name), text)?;
                write(&repo.recording(name), recording_text)?;
            }
        }
    }
    Ok(())
}

/// The hints folder, after making sure that every hint in it is for one of the scenarios named.
fn hints_for(folder: &str, names: &[String]) -> Result<PathBuf, String> {
    let folder = fs::canonicalize(folder).map_err(|e| format!("{folder}: {e}"))?;
    let mut folders = vec![folder.clone()];
    while let Some(next) = folders.pop() {
        let entries = fs::read_dir(&next).map_err(|e| format!("{}: {e}", next.display()))?;
        for entry in entries {
            let path = entry.map_err(|e| e.to_string())?.path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            let name = path
                .strip_prefix(&folder)
                .ok()
                .and_then(|name| name.to_str()?.strip_suffix(".json"))
                .map(|name| name.replace(std::path::MAIN_SEPARATOR, "/"));
            match name {
                Some(name) if names.contains(&name) => {}
                Some(name) => {
                    return Err(format!(
                        "{}: a hint for {name}, which isn't being rewritten",
                        path.display()
                    ));
                }
                None => return Err(format!("{}: a hint is a .json file", path.display())),
            }
        }
    }
    Ok(folder)
}

/// Runs the harness's two programs.
fn find(names: &[String], rewrites: &Path, seed: u32, hints: Option<&Path>) -> Result<(), String> {
    let versions = showdown::versions_json()?;
    let data = coverage::game_data()?.display().to_string();
    let parity = root().join("parity").display().to_string();
    let (to, seed) = (rewrites.display().to_string(), seed.to_string());
    let hints = hints.map_or("-".to_owned(), |hints| hints.display().to_string());
    let parts = cores().min(names.len());
    in_parts(parts, |part, parts| {
        let share = names.iter().skip(part).step_by(parts).map(String::as_str);
        let args: Vec<&str> = [&*versions, &parity, &to, &seed, &hints]
            .into_iter()
            .chain(share)
            .collect();
        harness::node("make-legal", &args)
    })?;
    in_parts(parts, |part, parts| {
        let (part, parts) = (part.to_string(), parts.to_string());
        harness::node(
            "kept-code",
            &[&versions, &data, &parity, &to, &part, &parts],
        )
    })
}

/// The scenarios with each result, the most common first.
fn by_result(all: &BTreeMap<String, Rewrite>) -> Vec<(&str, Vec<(&str, String)>)> {
    let mut results: BTreeMap<&str, Vec<(&str, String)>> = BTreeMap::new();
    for (name, rewrite) in all {
        let (result, detail) = match rewrite {
            Rewrite::Made { hand: Some(_), .. } => (BY_HAND, String::new()),
            Rewrite::Made { notes, .. } => ("rewritten", notes.join("\n")),
            Rewrite::Not { reason, detail } => (reason.as_str(), detail.clone()),
        };
        results.entry(result).or_default().push((name, detail));
    }
    let mut results: Vec<_> = results.into_iter().collect();
    results.sort_by_key(|(_, scenarios)| std::cmp::Reverse(scenarios.len()));
    results
}

/// How many scenarios had each result.
fn summary(all: &BTreeMap<String, Rewrite>) -> String {
    let mut text = String::new();
    for (result, scenarios) in by_result(all) {
        writeln!(text, "{:5}  {result}", scenarios.len()).expect("a string can be written to");
    }
    text
}

/// Every scenario by its result, with the first lines of the detail. For a rewritten one, that's
/// what to look at when reading it, and for one rewritten by hand, all that tells whether it still
/// tests the same thing.
fn describe(all: &BTreeMap<String, Rewrite>) -> String {
    let mut text = format!("# Legal teams\n\n```\n{}```\n", summary(all));
    for (result, scenarios) in by_result(all) {
        if result == BY_HAND {
            write!(text, "\n## {result}\n").expect("a string can be written to");
            for (name, _) in scenarios {
                if let Some(Rewrite::Made {
                    hand: Some(hand), ..
                }) = all.get(name)
                {
                    text.push_str(&describe_hand(name, hand));
                }
            }
        } else if result != ALREADY_LEGAL {
            write!(text, "\n## {result}\n\n").expect("a string can be written to");
            for (name, detail) in scenarios {
                let detail: Vec<&str> = detail.lines().take(3).collect();
                let detail = detail.join(" / ");
                let line = if detail.is_empty() {
                    format!("- `{name}`")
                } else {
                    format!("- `{name}`: {detail}")
                };
                writeln!(text, "{line}").expect("a string can be written to");
            }
        }
    }
    text
}

/// A rewrite written by hand: why, its subjects' code that it still runs, what it changed of
/// `about` and `expect`, its turns, and how to read it.
fn describe_hand(name: &str, hand: &Hand) -> String {
    let subjects = if hand.subjects.names.is_empty() {
        "it has no subjects".to_owned()
    } else {
        let names: Vec<String> = hand
            .subjects
            .names
            .iter()
            .map(|s| format!("`{s}`"))
            .collect();
        let (blocks, answers) = (hand.subjects.blocks, hand.subjects.answers);
        format!(
            "{}, unchanged: it runs all {} and {} that they ran",
            names.join(", "),
            counted(blocks, "block"),
            counted(answers, "roll answer"),
        )
    };
    let (before, after) = hand.turns;
    format!(
        "\n### `{name}`\n\n{}\n\n- Subjects: {subjects}.\n- Turns: {before} before, {after} after.\n\
         - `about`:{}- `expect`:{}- Read it: `cargo xtask parity view {name}`\n",
        hand.why,
        diff(&hand.about),
        diff(&hand.expect),
    )
}

/// A number of things, such as `1 block` or `2 blocks`.
fn counted(n: u32, thing: &str) -> String {
    format!("{n} {thing}{}", if n == 1 { "" } else { "s" })
}

/// Lines taken away and put in, as a diff, or that there are none.
fn diff(changed: &Changed) -> String {
    if changed.removed.is_empty() && changed.added.is_empty() {
        return " unchanged.\n".to_owned();
    }
    let lines = (changed.removed.iter().map(|line| format!("- {line}")))
        .chain(changed.added.iter().map(|line| format!("+ {line}")));
    let lines: Vec<String> = lines.map(|line| format!("  {line}\n")).collect();
    format!("\n\n  ```diff\n{}  ```\n\n", lines.concat())
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    path.parent()
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| fs::write(path, text))
        .map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_can_be_anywhere_and_the_rest_are_scenarios() {
        assert_eq!(
            Run::from_args(&["turn", "--seed", "3", "item/leftovers", "--dry-run"]),
            Ok(Run {
                dry: true,
                seed: 3,
                hints: None,
                names: vec!["turn", "item/leftovers"],
            })
        );
        assert_eq!(
            Run::from_args(&["--hints", "h", "move"]).map(|run| (run.hints, run.names)),
            Ok((Some("h"), vec!["move"]))
        );
        assert!(Run::from_args(&["--hints"]).is_err());
        assert!(Run::from_args(&["--seed"]).is_err());
        assert!(Run::from_args(&["--sed", "3"]).is_err());
    }

    #[test]
    fn the_report_groups_scenarios_by_why_they_have_no_rewrite() {
        let not = |reason: &str, detail: &str| Rewrite::Not {
            reason: reason.to_owned(),
            detail: detail.to_owned(),
        };
        let made = r#"{"text": "", "recording_text": "", "notes": ["n"], "scenario": {}}"#;
        let all = BTreeMap::from([
            ("a/one".to_owned(), not("Item Clause", "a\nb\nc\nd")),
            ("a/two".to_owned(), not("Item Clause", "")),
            ("b/three".to_owned(), serde_json::from_str(made).unwrap()),
        ]);
        assert_eq!(summary(&all), "    2  Item Clause\n    1  rewritten\n");
        let report = describe(&all);
        assert!(report.contains("## Item Clause\n\n- `a/one`: a / b / c\n- `a/two`\n"));
        assert!(report.contains("## rewritten\n\n- `b/three`: n\n"));
    }

    #[test]
    fn the_report_says_what_to_read_of_a_rewrite_by_hand() {
        let made = r#"{"text": "", "recording_text": "", "notes": [], "hand": {
            "why": "a fainted Pokémon has to be on the bench",
            "subjects": {"names": ["move:revivalblessing"], "blocks": 9, "answers": 1},
            "about": {"removed": [], "added": []},
            "expect": {"removed": ["|faint|p1b: A"], "added": ["|faint|p1b: B"]},
            "turns": [2, 3]
        }}"#;
        let all = BTreeMap::from([("move/x".to_owned(), serde_json::from_str(made).unwrap())]);
        assert_eq!(summary(&all), "    1  rewritten by hand\n");
        let report = describe(&all);
        for line in [
            "## rewritten by hand\n\n### `move/x`\n\na fainted Pokémon has to be on the bench\n",
            "- Subjects: `move:revivalblessing`, unchanged: it runs all 9 blocks and 1 roll answer that",
            "- Turns: 2 before, 3 after.\n- `about`: unchanged.\n- `expect`:\n",
            "  - |faint|p1b: A\n  + |faint|p1b: B\n",
            "- Read it: `cargo xtask parity view move/x`\n",
        ] {
            assert!(report.contains(line), "{line:?} isn't in:\n{report}");
        }
    }

    #[test]
    fn every_hint_is_for_a_scenario_being_rewritten() {
        let folder = std::env::temp_dir().join(format!("make-legal-hints-{}", std::process::id()));
        fs::create_dir_all(folder.join("move")).unwrap();
        fs::write(folder.join("move/a.json"), "{}").unwrap();
        let path = folder.display().to_string();
        assert!(hints_for(&path, &["move/a".to_owned()]).is_ok());
        let error = hints_for(&path, &["move/b".to_owned()]).unwrap_err();
        assert!(
            error.contains("a hint for move/a, which isn't being rewritten"),
            "{error}"
        );
        fs::remove_dir_all(&folder).unwrap();
    }
}
