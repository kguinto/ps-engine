//! The status page: how much of Showdown's behaviour the engine matches.
//!
//! `parity/status.json` keeps each scenario's verdict and a summary of the random
//! battles, and `parity/status.md` shows them. Both are in the repo, so a change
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
        // The commonest reason first.
        assert!(page.contains("| unported: Protect | 7 |\n| mismatch | 2 |"));
    }
}
