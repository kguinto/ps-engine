//! The status page: how much of Showdown's behaviour the engine matches.
//!
//! `parity/status.json` keeps each scenario's verdict and a summary of the random
//! battles, and `parity/status.md` shows them, with a link to the site that shows each
//! scenario step by step. Both are in the repo, so a change
//! shows what it affected. A scenario that matched has to keep matching, and the
//! number of random battles that match can't go down.

use std::collections::BTreeMap;
use std::fmt::Write;

use serde::{Deserialize, Serialize};

use crate::check::{Outcome, Verdict};

/// How every scenario went. Kept in the repo, so that a change shows what it affected.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Status {
    /// Each scenario's verdict, by its path.
    pub scenarios: BTreeMap<String, String>,
    /// The random battles, taken together.
    pub random: Random,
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
    /// What stopped the others, and how many.
    pub stopped_by: BTreeMap<String, usize>,
}

const MATCH: &str = "match";

/// The site for `main`, which `parity-site.yml` publishes.
const SITE: &str = "https://ps-engine-parity.pages.dev";

/// The first line of a verdict, which is all the status page keeps.
#[must_use]
pub fn short(verdict: &Verdict) -> String {
    match verdict {
        Verdict::Match => MATCH.to_owned(),
        Verdict::Mismatch(why) => {
            format!("mismatch: {}", why.lines().next().unwrap_or_default())
        }
        Verdict::Unported(what) => format!("unported: {what}"),
    }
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
                Verdict::Mismatch(_) => {
                    *random.stopped_by.entry("mismatch".to_owned()).or_default() += 1;
                }
                verdict @ Verdict::Unported(_) => {
                    *random.stopped_by.entry(short(verdict)).or_default() += 1;
                }
            }
        }
        random.average = shares / outcomes.len().max(1);
        random
    }
}

impl Status {
    /// Scenarios that matched before and don't now, and whether fewer random battles
    /// match. A scenario that's gone isn't included.
    #[must_use]
    pub fn worse_than(&self, before: &Self) -> Vec<String> {
        let mut worse: Vec<_> = before
            .scenarios
            .iter()
            .filter(|(_, verdict)| *verdict == MATCH)
            .filter_map(|(path, _)| {
                let now = self.scenarios.get(path)?;
                (now != MATCH).then(|| format!("{path}: {now}"))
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
        let scenarios = |status: &Self| {
            let matched = status.scenarios.values().filter(|v| *v == MATCH).count();
            format!("{matched} of {}", status.scenarios.len())
        };
        let battles = |random: &Random| format!("{} of {}", random.matched, random.battles);
        let average = |random: &Random| format!("{}.{}%", random.average / 10, random.average % 10);
        let mut page = format!(
            "\
<!-- Written by the parity job in CI, and updated on each push. -->

### Parity with Showdown

| | Before | After |
|---|---|---|
| Scenarios matched | {} | {} |
| Random battles matched | {} | {} |
| Average share of a random battle matched | {} | {} |
",
            scenarios(before),
            scenarios(self),
            battles(&before.random),
            battles(&self.random),
            average(&before.random),
            average(&self.random),
        );
        let matched =
            |status: &Self, path: &str| status.scenarios.get(path).is_some_and(|v| v == MATCH);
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

    /// The status page.
    #[must_use]
    pub fn to_markdown(&self) -> String {
        let total = self.scenarios.len();
        let matched = self.scenarios.values().filter(|v| *v == MATCH).count();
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
| Scenarios matched | {matched} of {total} |
| Random battles matched | {won} of {battles} |
| Average share of a random battle matched | {}.{}% |
",
            average / 10,
            average % 10,
        );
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

    fn outcome(verdict: Verdict, lines: usize) -> Outcome {
        Outcome {
            verdict,
            lines,
            of_lines: 200,
            steps: 0,
            step: None,
            engine_log: None,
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
        }
    }

    #[test]
    fn random_battles_are_summed_up() {
        let random = Random::new(&[
            outcome(Verdict::Match, 200),
            outcome(Verdict::Unported("Protect".to_owned()), 50),
            outcome(Verdict::Unported("Protect".to_owned()), 25),
            outcome(Verdict::Mismatch("step 3, log 7".to_owned()), 0),
        ]);
        assert_eq!((random.battles, random.matched), (4, 1));
        // (100% + 25% + 12.5% + 0%) / 4
        assert_eq!(random.average, 343);
        assert_eq!(random.stopped_by["unported: Protect"], 2);
        assert_eq!(random.stopped_by["mismatch"], 1);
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
        before.scenarios.insert("b".to_owned(), MATCH.to_owned());
        before.scenarios.insert("gone".to_owned(), MATCH.to_owned());
        let mut after = status("unported: Protect", 3);
        after.scenarios.insert("b".to_owned(), MATCH.to_owned());
        after.scenarios.insert("c".to_owned(), MATCH.to_owned());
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
        assert!(page.contains("| Random battles matched | 1 of 10 | 3 of 10 |"));
        assert!(page.contains("| 0.0% | 20.5% |"));
        assert!(page.contains("**Now matching:** `c`"));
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
        let page = status.to_markdown();
        assert!(page.contains("| Scenarios matched | 0 of 1 |"), "{page}");
        assert!(page.contains("| Random battles matched | 1 of 10 |"));
        assert!(page.contains("matched | 12.3% |"));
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
}
