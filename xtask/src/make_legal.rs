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

use std::collections::BTreeMap;
use std::fmt::Write;
use std::fs;
use std::path::Path;

use serde::Deserialize;

use crate::parity::{cores, in_parts, scenarios};
use crate::{checker, coverage, harness, repo, root, showdown};

const USAGE: &str = "usage: cargo xtask parity make-legal [--dry-run] [--seed <n>] [<scenario>...]";

/// What was asked for.
#[derive(Debug, PartialEq, Eq)]
struct Run<'a> {
    dry: bool,
    /// Decides which Pokémon fill the teams.
    seed: u32,
    names: Vec<&'a str>,
}

impl<'a> Run<'a> {
    fn from_args(args: &[&'a str]) -> Result<Self, String> {
        let mut run = Self {
            dry: false,
            seed: 0,
            names: Vec::new(),
        };
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            match *arg {
                "--dry-run" => run.dry = true,
                "--seed" => {
                    run.seed = args.next().and_then(|n| n.parse().ok()).ok_or(USAGE)?;
                }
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
    },
    /// Why there are none.
    Not { reason: String, detail: String },
}

/// Why a scenario that needs nothing has no rewrite, in the harness's words.
const ALREADY_LEGAL: &str = "already legal";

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
    let (rewrites, made) = (folder.join("rewrites"), folder.join("made"));
    find(&names, &rewrites, run.seed)?;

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

/// Runs the harness's two programs.
fn find(names: &[String], rewrites: &Path, seed: u32) -> Result<(), String> {
    let versions = showdown::versions_json()?;
    let data = coverage::game_data()?.display().to_string();
    let parity = root().join("parity").display().to_string();
    let (to, seed) = (rewrites.display().to_string(), seed.to_string());
    let parts = cores().min(names.len());
    in_parts(parts, |part, parts| {
        let share = names.iter().skip(part).step_by(parts).map(String::as_str);
        let args: Vec<&str> = [&*versions, &parity, &to, &seed]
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
/// what to look at when reading it.
fn describe(all: &BTreeMap<String, Rewrite>) -> String {
    let mut text = format!("# Legal teams\n\n```\n{}```\n", summary(all));
    for (result, scenarios) in by_result(all) {
        if result != ALREADY_LEGAL {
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
                names: vec!["turn", "item/leftovers"],
            })
        );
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
}
