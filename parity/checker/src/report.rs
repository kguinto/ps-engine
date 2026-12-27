//! The status page: how much of Showdown's behavior the engine matches.
//!
//! `status.json` keeps each scenario's verdict and a summary of the random
//! battles, and `status.md` shows them, with a link to the site that shows each
//! scenario step by step. Neither is in the repo: they're made from it, in
//! `.cache/parity/status/`. CI keeps them for each commit as an artifact, compares a pull
//! request's with its base's, and the site shows `main`'s as its status page. A scenario
//! that matched has to keep matching, and the number of random battles that match can't
//! go down.
//!
//! Both this page and the comment on a pull request count scenarios overall, then
//! separately for the battle engine and for effects, folder by folder
//! ([`scenario_kinds`]). That's worked out from the paths each time, so `status.json`
//! doesn't store it, and one written before the counts were split reads the same.
//!
//! Both also have how many effects the engine has ported, by kind (`ported_counts.rs`), and which
//! unported effects stop the most scenarios (`blockers.rs`).

use std::collections::BTreeMap;
use std::fmt::Write;

use serde::{Deserialize, Serialize};

use crate::blockers;
use crate::check::Outcome;
use crate::ported_counts::{self, PortedCounts};
use crate::scenario_kinds;
use crate::verdict::{Kind, Verdict};

/// How every scenario went. Kept in the repo, so that a change shows what it affected.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Status {
    /// The first line of each scenario's verdict, by its path.
    pub scenarios: BTreeMap<String, String>,
    /// The random battles, taken together.
    pub random: Random,
    /// How many effects with code the engine has ported, by kind (`ported_counts.rs`). Empty in a
    /// status from before they were counted.
    #[serde(default)]
    pub ported: BTreeMap<String, PortedCounts>,
}

/// How the random battles went.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Random {
    /// How many there are.
    pub battles: usize,
    /// How many match from start to end.
    pub matched: usize,
    /// How much of a battle's log matches before something goes wrong, on average, in
    /// tenths of a percent.
    pub average: usize,
    /// What stopped the others, and how many: `unported: Protect`, or `mismatch` for all of
    /// those together.
    pub stopped_by: BTreeMap<String, usize>,
}

/// The site for `main`, which `parity-site.yml` publishes.
const SITE: &str = "https://ps-engine-parity.pages.dev";

/// Whether a scenario's text in [`Status`] is a match.
fn is_match(headline: &str) -> bool {
    matches!(Kind::read(headline), Some((Kind::Match, _)))
}

impl Random {
    /// Sums up the random battles.
    #[must_use]
    pub fn new(outcomes: &[Outcome]) -> Self {
        let mut random = Self {
            battles: outcomes.len(),
            ..Self::default()
        };
        let mut shares = 0;
        for outcome in outcomes {
            shares += outcome.lines * 1000 / outcome.of_lines.max(1);
            match &outcome.verdict {
                Verdict::Match => random.matched += 1,
                // Where each one went wrong is different, so only count them.
                verdict @ Verdict::Mismatch(_) => {
                    let name = verdict.kind().name().to_owned();
                    *random.stopped_by.entry(name).or_default() += 1;
                }
                verdict @ Verdict::Unported(_) => {
                    *random.stopped_by.entry(verdict.headline()).or_default() += 1;
                }
            }
        }
        random.average = shares / outcomes.len().max(1);
        random
    }
}

impl Status {
    /// The scenarios that match, by path.
    pub fn matching(&self) -> impl Iterator<Item = &str> {
        let scenarios = self.scenarios.iter();
        scenarios
            .filter(|(_, v)| is_match(v))
            .map(|(path, _)| path.as_str())
    }

    /// Scenarios that matched before and don't now, and whether fewer random battles
    /// match. A scenario that's gone isn't included.
    #[must_use]
    pub fn worse_than(&self, before: &Self) -> Vec<String> {
        let mut worse: Vec<_> = before
            .scenarios
            .iter()
            .filter(|(_, headline)| is_match(headline))
            .filter_map(|(path, _)| {
                let now = self.scenarios.get(path)?;
                (!is_match(now)).then(|| format!("{path}: {now}"))
            })
            .collect();
        if self.random.battles == before.random.battles
            && self.random.matched < before.random.matched
        {
            worse.push(format!(
                "random battles matched: {}, from {}",
                self.random.matched, before.random.matched
            ));
        }
        worse
    }

    /// How this compares with an earlier status, for a pull request: the numbers
    /// before and after, which scenarios started or stopped matching, and what stops
    /// the most random battles.
    ///
    /// Two workflows find the comment by its first line, and `parity-site.yml` has a copy
    /// of that line, so change both together.
    #[must_use]
    pub fn comparison(&self, before: &Self) -> String {
        let mut scenario_rows = String::new();
        for ((label, after), (_, before)) in
            self.scenario_rows().into_iter().zip(before.scenario_rows())
        {
            writeln!(scenario_rows, "| {label} | {before} | {after} |")
                .expect("writing to a string");
        }
        let battles = |random: &Random| format!("{} of {}", random.matched, random.battles);
        let average = |random: &Random| format!("{}.{}%", random.average / 10, random.average % 10);
        let mut page = format!(
            "\
<!-- Written by the parity job in CI, and updated on each push. -->

### Parity with Showdown

| | Before | After |
|---|---|---|
{scenario_rows}| Random battles matched | {} | {} |
| Average share of a random battle matched | {} | {} |
",
            battles(&before.random),
            battles(&self.random),
            average(&before.random),
            average(&self.random),
        );
        let _ = write!(
            page,
            "\n#### Effects ported\n\n{}\n\n",
            ported_counts::EXPLANATION
        );
        page += "| | Before | After |\n|---|---|---|\n";
        page += &ported_counts::comparison(&self.ported, &before.ported);
        page += &blockers::comparison(&self.scenarios, &before.scenarios);
        let matched =
            |status: &Self, path: &str| status.scenarios.get(path).is_some_and(|v| is_match(v));
        let names = |paths: Vec<&String>| {
            let paths: Vec<_> = paths.iter().map(|path| format!("`{path}`")).collect();
            paths.join(", ")
        };
        let started: Vec<_> = self
            .scenarios
            .keys()
            .filter(|p| matched(self, p) && !matched(before, p))
            .collect();
        if !started.is_empty() {
            writeln!(page, "\n**Now matching:** {}", names(started)).expect("writing to a string");
        }
        let stopped: Vec<_> = before
            .scenarios
            .keys()
            .filter(|p| matched(before, p) && self.scenarios.contains_key(*p) && !matched(self, p))
            .collect();
        if !stopped.is_empty() {
            writeln!(page, "\n**No longer matching:** {}", names(stopped))
                .expect("writing to a string");
        }
        let top = self
            .random
            .stopped_by
            .iter()
            .max_by_key(|(reason, count)| (**count, std::cmp::Reverse(*reason)));
        if let Some((reason, count)) = top {
            writeln!(
                page,
                "\nWhat stops the most random battles: {reason} ({count})"
            )
            .expect("writing to a string");
        }
        page
    }

    /// The rows that count scenarios, overall, by kind and by folder.
    fn scenario_rows(&self) -> Vec<(String, scenario_kinds::Count)> {
        scenario_kinds::rows(&self.scenarios, is_match)
    }

    /// The status page, with `code`, the section on what of Showdown's code the scenarios
    /// run and verify, after its summary.
    #[must_use]
    pub fn to_markdown(&self, code: &str) -> String {
        let total = self.scenarios.len();
        let mut scenario_rows = String::new();
        for (label, count) in self.scenario_rows() {
            writeln!(scenario_rows, "| {label} | {count} |").expect("writing to a string");
        }
        let Random {
            battles,
            matched: won,
            average,
            stopped_by,
        } = &self.random;
        let mut page = format!(
            "\
<!-- Written by `cargo xtask parity check --write`. Don't edit. -->

# Parity with Pokémon Showdown

[See every scenario on `main` step by step]({SITE}).

| | |
|---|---|
{scenario_rows}| Random battles matched | {won} of {battles} |
| Average share of a random battle matched | {}.{}% |
{code}",
            average / 10,
            average % 10,
        );
        page += &ported_counts::to_markdown(&self.ported);
        page += &blockers::to_markdown(&self.scenarios);
        if !stopped_by.is_empty() {
            page += "\n## What stopped the random battles\n\n| | Battles |\n|---|---|\n";
            let mut reasons: Vec<_> = stopped_by.iter().collect();
            reasons.sort_by_key(|(reason, count)| (usize::MAX - **count, *reason));
            for (reason, count) in reasons {
                writeln!(page, "| {reason} | {count} |").expect("writing to a string");
            }
        }
        if total > 0 {
            page += "\n## Scenarios\n\n| | |\n|---|---|\n";
            for (path, verdict) in &self.scenarios {
                writeln!(page, "| {path} | {verdict} |").expect("writing to a string");
            }
        }
        page
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::verdict::tests::{line_differs, unported};

    const MATCH: &str = "match";

    fn outcome(verdict: Verdict, lines: usize) -> Outcome {
        Outcome {
            verdict,
            lines,
            of_lines: 200,
            steps: 0,
            step: None,
            engine_log: None,
            engine_partway: false,
        }
    }

    fn status(verdict: &str, matched: usize) -> Status {
        Status {
            scenarios: BTreeMap::from([("a".to_owned(), verdict.to_owned())]),
            random: Random {
                battles: 10,
                matched,
                ..Random::default()
            },
            ported: BTreeMap::new(),
        }
    }

    #[test]
    fn random_battles_are_summed_up() {
        let random = Random::new(&[
            outcome(Verdict::Match, 200),
            outcome(unported("Protect"), 50),
            outcome(unported("Protect"), 25),
            outcome(line_differs(3, 7, "a", "b"), 0),
        ]);
        assert_eq!((random.battles, random.matched), (4, 1));
        // (100% + 25% + 12.5% + 0%) / 4
        assert_eq!(random.average, 343);
        assert_eq!(random.stopped_by["unported: Protect"], 2);
        assert_eq!(random.stopped_by["mismatch"], 1);
    }

    #[test]
    fn a_status_from_before_effects_were_counted_shows_them_as_not_measured() {
        // As `status.json` was written before `ported` was added to it.
        let old = r#"{
            "scenarios": {"a": "match"},
            "random": {"battles": 10, "matched": 1, "average": 0, "stopped_by": {}}
        }"#;
        let before: Status = serde_json::from_str(old).unwrap();
        assert!(before.ported.is_empty());
        let mut after = status(MATCH, 1);
        after.ported = crate::ported_counts::now(&[]);
        let page = after.comparison(&before);
        assert!(
            page.contains("| Effects with code | not measured | "),
            "{page}"
        );
        // Every kind, not only the total.
        assert!(
            page.contains("| &emsp;Abilities | not measured | "),
            "{page}"
        );
    }

    #[test]
    fn a_status_from_before_effects_were_split_by_champions_still_compares() {
        // As `status.json` was written before `not_in_champions` was added to the counts.
        let old = r#"{
            "scenarios": {"a": "match"},
            "random": {"battles": 10, "matched": 1, "average": 0, "stopped_by": {}},
            "ported": {"ability": {"ported": 5, "quiet": 1, "unported": 4}}
        }"#;
        let before: Status = serde_json::from_str(old).unwrap();
        let mut after = status(MATCH, 1);
        after.ported = crate::ported_counts::now(&[]);
        let page = after.comparison(&before);
        assert!(
            page.contains("| &emsp;Abilities | 5 ported, 1 quiet, of 10 | "),
            "{page}"
        );
        assert!(page.contains(" in Champions (0 more not in Champions) |"));
    }

    #[test]
    fn only_losing_a_match_is_worse() {
        let before = status(MATCH, 5);
        assert!(before.worse_than(&before).is_empty());
        assert!(status(MATCH, 6).worse_than(&before).is_empty());
        assert_eq!(status(MATCH, 4).worse_than(&before).len(), 1);
        assert_eq!(status("unported: Protect", 5).worse_than(&before).len(), 1);
        assert!(before.worse_than(&status("mismatch: x", 5)).is_empty());
    }

    #[test]
    fn a_comparison_shows_both_sides_and_what_changed() {
        let mut before = status(MATCH, 1);
        before
            .scenarios
            .insert("turn/b".to_owned(), MATCH.to_owned());
        before
            .scenarios
            .insert("ability/gone".to_owned(), MATCH.to_owned());
        let mut after = status("unported: Protect", 3);
        after
            .scenarios
            .insert("turn/b".to_owned(), MATCH.to_owned());
        after
            .scenarios
            .insert("ability/c".to_owned(), MATCH.to_owned());
        after.random.average = 205;
        after.random.stopped_by = BTreeMap::from([
            ("unported: Protect".to_owned(), 5),
            ("mismatch".to_owned(), 2),
        ]);
        let page = after.comparison(&before);
        assert!(
            page.contains("| Scenarios matched | 3 of 3 | 2 of 3 |"),
            "{page}"
        );
        assert!(page.contains("| Battle engine scenarios matched | 1 of 1 | 1 of 1 |"));
        assert!(page.contains("| &emsp;in `turn/` | 1 of 1 | 1 of 1 |"));
        assert!(page.contains("| Effect scenarios matched | 1 of 1 | 1 of 1 |"));
        assert!(page.contains("| &emsp;in `move/` | 0 of 0 | 0 of 0 |"));
        assert!(page.contains("| Random battles matched | 1 of 10 | 3 of 10 |"));
        assert!(page.contains("| 0.0% | 20.5% |"));
        // Ported effects weren't counted before; what stops scenarios is from the verdicts.
        after.ported = crate::ported_counts::now(&[]);
        let page = after.comparison(&before);
        assert!(page.contains("#### Effects ported"));
        assert!(page.contains(crate::ported_counts::EXPLANATION));
        assert!(
            page.contains("| Effects with code | not measured | "),
            "{page}"
        );
        assert!(page.contains("| unported: Protect | 0 | 1 |"));
        assert!(page.contains("**Now matching:** `ability/c`"));
        // A scenario that's gone isn't counted as no longer matching.
        assert!(page.contains("**No longer matching:** `a`\n"));
        assert!(page.contains("What stops the most random battles: unported: Protect (5)"));
        // Otherwise the site's workflow would start a second comment.
        let workflow = include_str!("../../../.github/workflows/parity-site.yml");
        let first = page.lines().next().unwrap();
        assert!(workflow.contains(&format!("marker='{first}'")), "{first}");
    }

    #[test]
    fn a_comparison_with_nothing_changed_has_no_lists() {
        let status = status("unported: battle start", 0);
        let page = status.comparison(&status);
        assert!(!page.contains("Now matching") && !page.contains("No longer"));
        assert!(page.contains("| Scenarios matched | 0 of 1 | 0 of 1 |"));
    }

    #[test]
    fn the_page_shows_the_numbers() {
        let mut status = status("unported: battle start", 1);
        status.random.average = 123;
        status.random.stopped_by = BTreeMap::from([
            ("mismatch".to_owned(), 2),
            ("unported: Protect".to_owned(), 7),
        ]);
        let page = status.to_markdown("\n## Showdown's code\n");
        assert!(page.contains("| Scenarios matched | 0 of 1 |"), "{page}");
        // `a` is in no folder, so it's only in the total.
        assert!(page.contains("| Battle engine scenarios matched | 0 of 0 |"));
        assert!(page.contains("| Random battles matched | 1 of 10 |"));
        assert!(page.contains("matched | 12.3% |\n\n## Showdown's code\n\n## Effects ported"));
        let at = |text: &str| page.find(text).unwrap_or_else(|| panic!("{text}"));
        assert!(at("## Effects ported") < at("## What stopped the scenarios"));
        assert!(at("| unported: battle start | 1 |") < at("## What stopped the random battles"));
        // The link goes where the workflow publishes.
        let workflow = include_str!("../../../.github/workflows/parity-site.yml");
        let project = SITE
            .strip_prefix("https://")
            .and_then(|site| site.strip_suffix(".pages.dev"))
            .unwrap();
        assert!(page.contains(&format!("]({SITE})")));
        assert!(workflow.contains(&format!("PROJECT: {project} ")));
        // The commonest reason first.
        assert!(page.contains("| unported: Protect | 7 |\n| mismatch | 2 |"));
    }

    #[test]
    fn a_status_from_before_the_kinds_reads_the_same() {
        // `status.json` as written before scenarios were counted by kind.
        let old = r#"{
  "scenarios": { "start/a": "match", "move/b": "unported: move: Protect" },
  "random": { "battles": 2, "matched": 0, "average": 50, "stopped_by": { "mismatch": 2 } }
}"#;
        let before: Status = serde_json::from_str(old).unwrap();
        let page = before.comparison(&before);
        assert!(
            page.contains("| Scenarios matched | 1 of 2 | 1 of 2 |"),
            "{page}"
        );
        assert!(page.contains("| Battle engine scenarios matched | 1 of 1 | 1 of 1 |"));
        assert!(page.contains("| &emsp;in `move/` | 0 of 1 | 0 of 1 |"));
    }
}
