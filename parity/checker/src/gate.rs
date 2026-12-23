//! Decides whether the parity check passes: `cargo xtask parity check`, which CI runs too.
//!
//! It checks every scenario against its recording, and the random battles if they've been
//! recorded; otherwise their last numbers are kept. It fails if:
//!
//! - a scenario that matched no longer does, or fewer random battles match;
//! - a scenario has no recording, or one made from an older version of it or on the wrong
//!   Showdown;
//! - a recording's scenario is gone;
//! - a scenario's folder is neither battle engine nor effects;
//! - `parity/status.json` or `status.md` is out of date, unless it's writing them.
//!
//! The order matters. Reports are written before it fails, so that a regression shows up in
//! them. The status is written last, so that one that lost a match is never saved: the next
//! check would take it for how things were.
//!
//! A mismatch alone isn't a failure, because the engine is built a part at a time. It's
//! printed, and it's in the status.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::battle_files::BattleFiles;
use crate::disk::{read_json, write_file};
use crate::exercised::Exercised;
use crate::job_summary::{self, Differing};
use crate::report::{Random, Status};
use crate::scenario_kinds;
use crate::verdict::Verdict;

/// What to do besides checking.
#[derive(Clone, Copy, Debug)]
pub enum Mode<'a> {
    /// Nothing. The status has to be up to date.
    Check,
    /// Update the status.
    Write,
    /// Write reports, as CI does. The status has to be up to date.
    Compare {
        /// A folder with another `status.json` and `exercised.json` to compare with. One
        /// that's missing counts as empty.
        before: &'a Path,
        /// Where to write the reports: `comparison.md`, for the comment on a pull request;
        /// `mismatches.md`, what differs, if anything does; and `random.txt`, the random
        /// battles worth viewing, a name on each line.
        reports: &'a Path,
    },
}

/// What was found, before deciding anything.
struct Found {
    status: Status,
    /// What's wrong with the files themselves.
    problems: Vec<String>,
    mismatches: Vec<Differing>,
    random_mismatches: Vec<Differing>,
}

/// Checks everything, giving `say` the text to print as it goes.
///
/// # Errors
///
/// If the check fails, with every reason there is.
pub fn run(files: &BattleFiles, mode: &Mode<'_>, say: &mut dyn FnMut(&str)) -> Result<(), String> {
    let status_file = files.repo.status();
    let page_file = files.repo.status_page();
    let before: Status = read_or_empty(&status_file)?;

    let found = check_all(files, &before, say)?;
    let status = &found.status;
    let page = status.to_markdown();
    say(page.split("\n## Scenarios").next().unwrap_or(&page));

    if let Mode::Compare {
        before: base,
        reports,
    } = mode
    {
        write_reports(files, &found, base, reports, say)?;
    }

    let mut problems = found.problems;
    for worse in status.worse_than(&before) {
        problems.push(format!("this used to match: {worse}"));
    }
    if !problems.is_empty() {
        return Err(problems.join("\n"));
    }

    if matches!(mode, Mode::Write) {
        let json = serde_json::to_string_pretty(status).map_err(|e| e.to_string())? + "\n";
        write_file(&status_file, &json)?;
        write_file(&page_file, &page)
    } else if *status != before || fs::read_to_string(&page_file).ok().as_ref() != Some(&page) {
        Err("parity/status.md is out of date: run `cargo xtask parity check --write`".to_owned())
    } else {
        Ok(())
    }
}

/// Checks every scenario and random battle, and looks for recordings left behind.
fn check_all(
    files: &BattleFiles,
    before: &Status,
    say: &mut dyn FnMut(&str),
) -> Result<Found, String> {
    let mut problems = Vec::new();
    let (mut mismatches, mut random_mismatches) = (Vec::new(), Vec::new());
    let mut scenarios = BTreeMap::new();
    for path in files.scenarios()? {
        let name = files.name(&path);
        match files.check_scenario(&path) {
            Ok(outcome) => {
                scenarios.insert(name.clone(), outcome.verdict.headline());
                if let Verdict::Mismatch(mismatch) = outcome.verdict {
                    say(&format!("{name}: mismatch\n  {mismatch}\n"));
                    mismatches.push(Differing { name, mismatch });
                }
            }
            Err(why) => problems.push(format!("{name}: {why}")),
        }
    }
    // Its scenarios would count in the total but in neither kind, so the pages wouldn't add
    // up.
    for folder in scenario_kinds::unknown_folders(scenarios.keys()) {
        problems.push(format!(
            "parity/scenarios/{folder} is neither battle engine nor effects: add it to \
             `FOLDERS` in parity/checker/src/scenario_kinds.rs"
        ));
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
            if let Verdict::Mismatch(mismatch) = &outcome.verdict {
                say(&format!("random battle {name}: mismatch\n  {mismatch}\n"));
                random_mismatches.push(Differing {
                    name: format!("random/{name}"),
                    mismatch: mismatch.clone(),
                });
            }
        }
        let outcomes: Vec<_> = outcomes.into_iter().map(|(_, o)| o).collect();
        Random::new(&outcomes)
    } else {
        say("the random battles weren't checked: run `cargo xtask parity record` first\n");
        before.random.clone()
    };

    Ok(Found {
        status: Status { scenarios, random },
        problems,
        mismatches,
        random_mismatches,
    })
}

/// Writes CI's reports, comparing with the files in `base`.
fn write_reports(
    files: &BattleFiles,
    found: &Found,
    base: &Path,
    reports: &Path,
    say: &mut dyn FnMut(&str),
) -> Result<(), String> {
    let base_status: Status = read_or_empty(&base.join("status.json"))?;
    // It's written by the base's code, which may write it in another form. That's not a
    // reason to fail, but the comment says so, in case the file is damaged.
    let base_exercised: Option<Exercised> = read_or_empty(&base.join("exercised.json"))
        .map_err(|why| {
            say(&format!(
                "what the scenarios tested before can't be read: {why}\n"
            ));
        })
        .ok();
    let exercised: Exercised = read_or_empty(&files.repo.exercised())?;
    let comparison = format!(
        "{}\n{}",
        found.status.comparison(&base_status),
        exercised.comparison(base_exercised.as_ref())
    );
    write_file(&reports.join("comparison.md"), &comparison)?;
    let random = job_summary::one_of_each_kind(&found.random_mismatches);
    let names: Vec<_> = random.iter().map(|m| m.name.as_str()).collect();
    write_file(&reports.join("random.txt"), &names.join("\n"))?;
    let total = found.mismatches.len() + found.random_mismatches.len();
    let shown: Vec<_> = found.mismatches.iter().chain(random).collect();
    if let Some(text) = job_summary::summary(&shown, total) {
        write_file(&reports.join("mismatches.md"), &text)?;
    }
    Ok(())
}

/// Reads a JSON file, or gives an empty value if there isn't one.
fn read_or_empty<T: Default + serde::de::DeserializeOwned>(path: &Path) -> Result<T, String> {
    if path.exists() {
        read_json(path)
    } else {
        Ok(T::default())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;
    use crate::site::tests::Folder;

    const SCENARIO: &str = include_str!("../tests/example/scenario.json");
    const RECORDING: &str = include_str!("../tests/example/recording.json");

    /// A repo with the example as its only scenario, `turn/example`, and an up-to-date
    /// status. The engine stops at its first attack, so its verdict is "unported".
    struct Repo(Folder);

    impl Repo {
        fn new(test: &str) -> Self {
            let repo = Self(Folder::new(&format!("gate-{test}")));
            repo.write("parity/versions.toml", include_str!("../../versions.toml"));
            repo.write("parity/scenarios/turn/example.json", SCENARIO);
            repo.write("parity/recordings/turn/example.json", RECORDING);
            repo.run(&Mode::Write).1.unwrap();
            repo
        }

        fn write(&self, file: &str, text: &str) {
            write_file(&self.0.0.join(file), text).unwrap();
        }

        fn read(&self, file: &str) -> String {
            fs::read_to_string(self.0.0.join(file)).unwrap()
        }

        fn has(&self, file: &str) -> bool {
            self.0.0.join(file).exists()
        }

        /// What it printed, and whether it passed.
        fn run(&self, mode: &Mode<'_>) -> (String, Result<(), String>) {
            let mut said = String::new();
            let files = BattleFiles::at(&self.0.0).unwrap();
            let result = run(&files, mode, &mut |text| said.push_str(text));
            (said, result)
        }

        /// Checks as CI does, comparing with the folder `base`.
        fn compare(&self) -> (String, Result<(), String>) {
            self.run(&Mode::Compare {
                before: &self.0.0.join("base"),
                reports: &self.0.0.join("reports"),
            })
        }

        /// Saves a status where the example matched, so now it no longer does.
        fn matched_before(&self) {
            let status = self.read("parity/status.json");
            let matched = status.replace("unported: move: Raging Fury", "match");
            assert_ne!(status, matched);
            self.write("parity/status.json", &matched);
        }

        /// Records one random battle, the example again.
        fn record_random(&self) {
            let battle = format!("{{\"scenario\":{SCENARIO},\"recording\":{RECORDING}}}");
            self.write(".cache/parity/random/0001.json", &battle);
            self.write(".cache/parity/random/done", "");
        }
    }

    #[test]
    fn an_up_to_date_status_passes() {
        let (said, result) = Repo::new("passes").run(&Mode::Check);
        assert_eq!(result, Ok(()));
        assert!(said.contains("| Scenarios matched | 0 of 1 |"), "{said}");
        assert!(said.contains("| Battle engine scenarios matched | 0 of 1 |"));
        assert!(said.contains("| &emsp;in `turn/` | 0 of 1 |"));
        // The list of scenarios is only in the page.
        assert!(!said.contains("turn/example"), "{said}");
    }

    #[test]
    fn a_folder_of_neither_kind_fails() {
        let repo = Repo::new("unknown-folder");
        repo.write("parity/scenarios/new/example.json", SCENARIO);
        repo.write("parity/recordings/new/example.json", RECORDING);
        let why = repo.run(&Mode::Write).1.unwrap_err();
        assert!(
            why.contains("parity/scenarios/new is neither battle engine nor effects"),
            "{why}"
        );
    }

    #[test]
    fn a_lost_match_fails_but_the_reports_are_written() {
        let repo = Repo::new("lost");
        repo.write("base/status.json", &repo.read("parity/status.json"));
        repo.matched_before();
        let why = repo.compare().1.unwrap_err();
        assert_eq!(
            why,
            "this used to match: turn/example: unported: move: Raging Fury"
        );
        assert!(repo.read("reports/comparison.md").contains("| 0 of 1 |"));
        assert_eq!(repo.read("reports/random.txt"), "");
        // Nothing differs, so there's nothing to show.
        assert!(!repo.has("reports/mismatches.md"));
    }

    #[test]
    fn a_status_that_lost_a_match_is_not_saved() {
        let repo = Repo::new("write-lost");
        repo.matched_before();
        let files = ["parity/status.json", "parity/status.md"];
        let before = files.map(|file| repo.read(file));
        let why = repo.run(&Mode::Write).1.unwrap_err();
        assert!(why.starts_with("this used to match: "), "{why}");
        assert_eq!(files.map(|file| repo.read(file)), before);
    }

    #[test]
    fn a_status_out_of_date_fails_until_it_is_written() {
        let repo = Repo::new("stale");
        for (file, text) in [
            ("parity/status.md", "old"),
            (
                "parity/status.json",
                "{\"scenarios\":{},\"random\":{\"battles\":0,\"matched\":0,\"average\":0,\"stopped_by\":{}}}",
            ),
        ] {
            repo.write(file, text);
            let why = repo.run(&Mode::Check).1.unwrap_err();
            assert!(why.contains("status.md is out of date"), "{file}: {why}");
            assert_eq!(repo.read(file), text);
            assert_eq!(repo.run(&Mode::Write).1, Ok(()));
            assert_eq!(repo.run(&Mode::Check).1, Ok(()));
        }
    }

    #[test]
    fn a_recording_with_no_scenario_is_reported_with_every_other_problem() {
        let repo = Repo::new("orphan");
        repo.write("parity/recordings/turn/gone.json", RECORDING);
        repo.write("parity/scenarios/turn/new.json", SCENARIO);
        repo.matched_before();
        let why = repo.run(&Mode::Write).1.unwrap_err();
        let lines: Vec<_> = why.lines().collect();
        assert_eq!(lines.len(), 3, "{why}");
        assert!(lines[0].starts_with("turn/new: not recorded yet"));
        assert!(lines[1].starts_with("parity/recordings/turn/gone.json has no scenario"));
        assert!(lines[2].starts_with("this used to match: turn/example"));
    }

    #[test]
    fn random_battles_that_are_not_recorded_keep_their_last_numbers() {
        let repo = Repo::new("random");
        repo.record_random();
        assert_eq!(repo.run(&Mode::Write).1, Ok(()));
        let status = repo.read("parity/status.json");
        assert!(status.contains("\"battles\": 1"), "{status}");
        // Without this file, the recording was interrupted.
        fs::remove_file(repo.0.0.join(".cache/parity/random/done")).unwrap();
        let (said, result) = repo.run(&Mode::Write);
        assert_eq!(result, Ok(()));
        assert!(said.contains("the random battles weren't checked"));
        assert_eq!(repo.read("parity/status.json"), status);
    }

    #[test]
    fn an_earlier_exercised_file_that_cannot_be_read_is_not_a_failure() {
        let repo = Repo::new("exercised");
        repo.write("base/exercised.json", "{\"another\":\"form\"}");
        let (said, result) = repo.compare();
        assert_eq!(result, Ok(()));
        assert!(said.contains("tested before can't be read: "), "{said}");
        let comparison = repo.read("reports/comparison.md");
        assert!(comparison.contains("couldn't be read"), "{comparison}");
    }

    #[test]
    fn a_mismatch_is_printed_and_reported_but_does_not_fail() {
        let repo = Repo::new("mismatch");
        let mut recording: Value = serde_json::from_str(RECORDING).unwrap();
        recording["setup"]["sides"][0]["pokemon"][0]["stats"]["spe"] = 1.into();
        let recording = recording.to_string();
        repo.write("parity/recordings/turn/example.json", &recording);
        assert_eq!(repo.run(&Mode::Write).1, Ok(()));
        let (said, result) = repo.compare();
        assert_eq!(result, Ok(()));
        assert!(said.contains("turn/example: mismatch\n  "), "{said}");
        assert!(repo.read("reports/mismatches.md").contains("turn/example"));
    }
}
