//! Decides whether the parity check passes: `cargo xtask parity check`, which CI runs too.
//!
//! It checks every scenario against its recording, and the random battles if they've been
//! recorded; otherwise their last numbers are kept. It fails if:
//!
//! - a scenario that matched no longer does, or fewer random battles match. When comparing,
//!   as CI does, that's compared with the base's status; otherwise with the last one written
//!   here;
//! - when comparing, something that was verified on the base no longer is;
//! - when comparing, `verified.json` was made from other scenarios than those that match
//!   now, since then what's verified can't be compared. Otherwise that's only said, as a
//!   reminder to run `cargo xtask parity coverage`;
//! - a scenario has no recording, or one made from an older version of it or on the wrong
//!   Showdown;
//! - a recording's scenario is gone;
//! - a scenario's folder is neither battle engine nor effects.
//!
//! The status files are in `.cache/parity/status/` (`Repo::status_folder`), which Git
//! ignores: CI makes them for each commit. `--write` writes them, and so does comparing,
//! so that CI can keep them.
//!
//! The order matters. Reports are written before it fails, so that a regression shows up in
//! them. When writing, the status is written last, so that one that lost a match is never
//! saved: the next check would take it for how things were. Comparing writes it whatever
//! happens, since there the base is how things were.
//!
//! A mismatch alone isn't a failure, because the engine is built a part at a time. It's
//! printed, and it's in the status.

use std::collections::BTreeMap;
use std::path::Path;

use crate::battle_files::BattleFiles;
use crate::ci_reports;
use crate::disk::{read_or_empty, write_file};
use crate::exercised::Exercised;
use crate::job_summary::Differing;
use crate::ported_counts;
use crate::report::{Random, Status};
use crate::scenario_kinds;
use crate::verdict::Verdict;
use crate::verified::Verified;

/// What to do besides checking.
#[derive(Clone, Copy, Debug)]
pub enum Mode<'a> {
    /// Nothing.
    Check,
    /// Update the status.
    Write,
    /// Write reports, as CI does, and the status.
    Compare {
        /// A folder with the base's `status.json`, `exercised.json` and `verified.json` to
        /// compare with. One that's missing counts as empty.
        before: &'a Path,
        /// Where to write the reports: `comparison.md`, for the comment on a pull request;
        /// `mismatches.md`, what differs, if anything does; and `random.txt`, the random
        /// battles worth viewing, a name on each line.
        reports: &'a Path,
    },
}

/// What was found, before deciding anything.
pub(crate) struct Found {
    pub(crate) status: Status,
    /// What's wrong with the files themselves.
    pub(crate) problems: Vec<String>,
    pub(crate) mismatches: Vec<Differing>,
    pub(crate) random_mismatches: Vec<Differing>,
}

/// Checks everything, giving `say` the text to print as it goes.
///
/// # Errors
///
/// If the check fails, with every reason there is.
pub fn run(files: &BattleFiles, mode: &Mode<'_>, say: &mut dyn FnMut(&str)) -> Result<(), String> {
    let status_file = files.repo.status();
    let page_file = files.repo.status_page();
    let before: Status = match mode {
        Mode::Compare { before, .. } => read_or_empty(&before.join("status.json"))?,
        Mode::Check | Mode::Write => read_or_empty(&status_file)?,
    };

    let found = check_all(files, &before, say)?;
    let status = &found.status;
    let exercised: Exercised = read_or_empty(&files.repo.exercised())?;
    let verified: Verified = read_or_empty(&files.repo.verified())?;
    let page = status.to_markdown(&verified.to_markdown(&exercised));
    say(page.split("\n## Scenarios").next().unwrap_or(&page));

    let mut problems = found.problems.clone();
    if let Mode::Compare {
        before: base,
        reports,
    } = mode
    {
        problems.extend(ci_reports::write(
            &found,
            &before,
            (&exercised, &verified),
            base,
            reports,
            say,
        )?);
    }

    for worse in status.worse_than(&before) {
        problems.push(format!("this used to match: {worse}"));
    }
    let differs = verified.out_of_date(status.matching(), &mut |name| {
        files
            .load(name)
            .ok()
            .map(|(_, recording)| recording.showdown)
    });
    // It's made from the status, so that has to be written first.
    if !differs.is_empty() {
        let out_of_date = format!(
            "verified.json is out of date: run `cargo xtask parity coverage`, then \
             `cargo xtask parity check --write` again\n  {}",
            differs.join("\n  ")
        );
        if matches!(mode, Mode::Compare { .. }) {
            problems.push(out_of_date);
        } else {
            say(&format!("{out_of_date}\n"));
        }
    }

    let write = || -> Result<(), String> {
        let json = serde_json::to_string_pretty(status).map_err(|e| e.to_string())? + "\n";
        write_file(&status_file, &json)?;
        write_file(&page_file, &page)
    };
    match mode {
        Mode::Compare { .. } => write()?,
        Mode::Write if problems.is_empty() => write()?,
        Mode::Check | Mode::Write => {}
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.join("\n"))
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
        status: Status {
            scenarios,
            random,
            ported: ported_counts::now(&parity_files::exclusions(&files.repo)?),
        },
        problems,
        mismatches,
        random_mismatches,
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use serde_json::Value;

    use super::*;
    use crate::site::tests::Folder;

    const SCENARIO: &str = include_str!("../tests/example/scenario.json");
    const RECORDING: &str = include_str!("../tests/example/recording.json");

    /// Where the status files are, in a repo.
    const STATUS: &str = ".cache/parity/status/status.json";
    const PAGE: &str = ".cache/parity/status/status.md";
    const VERIFIED: &str = ".cache/parity/status/verified.json";

    /// A repo with the example as its only scenario, `turn/example`, and an up-to-date
    /// status. The engine stops at its first attack, so its verdict is "unported".
    struct Repo(Folder);

    impl Repo {
        fn new(test: &str) -> Self {
            let repo = Self(Folder::new(&format!("gate-{test}")));
            repo.write("parity/versions.toml", include_str!("../../versions.toml"));
            repo.write(
                "parity/coverage-excluded.toml",
                include_str!("../../coverage-excluded.toml"),
            );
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

        /// Saves a status where the example matched, so now it no longer does: the last one
        /// written, or with `base`, the base's.
        fn matched_before(&self, base: bool) {
            let status = self.read(STATUS);
            let matched = status.replace("unported: move: Power Shift", "match");
            assert_ne!(status, matched);
            self.write(if base { "base/status.json" } else { STATUS }, &matched);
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
    fn a_lost_match_fails_but_the_reports_and_status_are_written() {
        let repo = Repo::new("lost");
        repo.matched_before(true);
        // The base is what counts, not the last status written here.
        repo.matched_before(false);
        repo.write(STATUS, "{}");
        let why = repo.compare().1.unwrap_err();
        assert_eq!(
            why,
            "this used to match: turn/example: unported: move: Power Shift"
        );
        assert!(repo.read("reports/comparison.md").contains("| 0 of 1 |"));
        assert_eq!(repo.read("reports/random.txt"), "");
        // Nothing differs, so there's nothing to show.
        assert!(!repo.has("reports/mismatches.md"));
        assert!(repo.read(STATUS).contains("unported: move: Power Shift"));
        assert!(repo.read(PAGE).contains("| Scenarios matched | 0 of 1 |"));
    }

    #[test]
    fn a_status_that_lost_a_match_is_not_saved() {
        let repo = Repo::new("write-lost");
        repo.matched_before(false);
        let files = [STATUS, PAGE];
        let before = files.map(|file| repo.read(file));
        let why = repo.run(&Mode::Write).1.unwrap_err();
        assert!(why.starts_with("this used to match: "), "{why}");
        assert_eq!(files.map(|file| repo.read(file)), before);
    }

    #[test]
    fn only_writing_and_comparing_write_the_status() {
        let repo = Repo::new("no-status");
        fs::remove_dir_all(repo.0.0.join(".cache/parity/status")).unwrap();
        assert_eq!(repo.run(&Mode::Check).1, Ok(()));
        assert!(!repo.has(STATUS));
        assert_eq!(repo.compare().1, Ok(()));
        assert!(repo.has(STATUS) && repo.has(PAGE));
        repo.write(PAGE, "old");
        assert_eq!(repo.run(&Mode::Check).1, Ok(()));
        assert_eq!(repo.read(PAGE), "old");
        assert_eq!(repo.run(&Mode::Write).1, Ok(()));
        assert!(repo.read(PAGE).contains("| Scenarios matched | 0 of 1 |"));
    }

    #[test]
    fn a_recording_with_no_scenario_is_reported_with_every_other_problem() {
        let repo = Repo::new("orphan");
        repo.write("parity/recordings/turn/gone.json", RECORDING);
        repo.write("parity/scenarios/turn/new.json", SCENARIO);
        repo.matched_before(false);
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
        let status = repo.read(STATUS);
        assert!(status.contains("\"battles\": 1"), "{status}");
        // Without this file, the recording was interrupted.
        fs::remove_file(repo.0.0.join(".cache/parity/random/done")).unwrap();
        let (said, result) = repo.run(&Mode::Write);
        assert_eq!(result, Ok(()));
        assert!(said.contains("the random battles weren't checked"));
        assert_eq!(repo.read(STATUS), status);
    }

    /// `verified.json` with these scenarios and verified effects, on Showdown `abc`.
    fn verified_json(scenarios: &[&str], effects: &[&str]) -> String {
        let effects: Vec<_> = effects
            .iter()
            .map(|e| format!("\"{e}\":{{\"scenarios\":[\"turn/x\"],\"subject_of\":[\"turn/x\"]}}"))
            .collect();
        format!(
            "{{\"showdown\":\"abc\",\"scenarios\":{},\"effects\":{{{}}},\"engine\":{{}},\
             \"outcomes\":{{}}}}",
            serde_json::to_string(scenarios).unwrap(),
            effects.join(",")
        )
    }

    #[test]
    fn verified_json_from_other_scenarios_fails_only_the_comparison() {
        let repo = Repo::new("verified-out-of-date");
        repo.write(VERIFIED, &verified_json(&["turn/example"], &[]));
        let (said, result) = repo.run(&Mode::Check);
        assert_eq!(result, Ok(()));
        assert!(said.contains("verified.json is out of date"), "{said}");
        assert!(
            said.contains("\n  turn/example no longer matches"),
            "{said}"
        );
        repo.write(PAGE, "");
        let (said, result) = repo.run(&Mode::Write);
        assert_eq!(result, Ok(()));
        assert!(said.contains("run `cargo xtask parity coverage`"), "{said}");
        assert!(
            repo.read(PAGE)
                .contains("| Effects tested in full | 0 of 0 | 0 of 0 |")
        );
        let why = repo.compare().1.unwrap_err();
        assert!(why.contains("verified.json is out of date"), "{why}");
    }

    #[test]
    fn something_verified_before_and_not_now_fails_the_comparison() {
        let repo = Repo::new("verified-lost");
        repo.write(VERIFIED, &verified_json(&[], &[]));
        repo.run(&Mode::Write).1.unwrap();
        repo.write(
            "base/verified.json",
            &verified_json(&["turn/x"], &["item:x"]),
        );
        let why = repo.compare().1.unwrap_err();
        assert!(
            why.contains("this used to be verified: effect item:x")
                && !why.contains("verified: this used"),
            "{why}"
        );
        let comparison = repo.read("reports/comparison.md");
        assert!(
            comparison.contains("**No longer verified:** `item:x`"),
            "{comparison}"
        );
        // Verified before on another Showdown says nothing about now.
        repo.write(
            "base/verified.json",
            &verified_json(&["turn/x"], &["item:x"]).replace("abc", "def"),
        );
        assert_eq!(repo.compare().1, Ok(()));
        // One that can't be read fails, rather than finding nothing lost.
        repo.write("base/verified.json", "{\"another\":\"form\"}");
        let why = repo.compare().1.unwrap_err();
        assert!(
            why.contains("what was verified before can't be read"),
            "{why}"
        );
        assert!(
            repo.read("reports/comparison.md")
                .contains("couldn't be read")
        );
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
