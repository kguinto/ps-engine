//! The report `cargo xtask parity explore` writes on the new random battles it played:
//! how many match the engine, and the rest grouped by their first difference, each group
//! with how many battles are in it and its smallest example, as markdown and JSON.
//!
//! [`first_difference::key`] decides the groups. Groups that
//! differ from Showdown come first, then those that stop at something unported, each most
//! battles first, then by key. The smallest example is the one that first goes wrong
//! soonest, as it has the fewest steps to cut, then the shortest, then the lowest number.
//! A battle that goes wrong outside any step, such as in its setup or with a failure
//! before it starts, counts as going wrong soonest of all, at step 0: there's nothing
//! before it to cut. A failure after the last step has no step either, and ranks the same,
//! which is rare enough not to need its own rule.
//! The report depends only on the battles, never on the order they were checked in.
//!
//! A battle's number is all it takes to make it again: the harness makes the teams, the
//! choices and Showdown's seed from it. Numbers the run meant to play but has no battle for
//! are listed apart, since the harness failed on them, and the error is in its output.
//! So are battles it recorded that couldn't be checked, such as one whose file can't be
//! read, with the reason, as [`explore_battles`](crate::explore_battles) explains: they're
//! counted as played, but in no group.
//!
//! [`nightly_issue`](crate::nightly_issue) reads the JSON back, to tell GitHub.

use std::collections::BTreeMap;
use std::fmt::Write;

use serde::{Deserialize, Serialize};

use crate::first_difference;
use crate::verdict::{Kind, Verdict};

/// A new random battle, checked.
#[derive(Clone, Debug)]
pub struct Played {
    /// Its number, which the harness made it from.
    pub number: u32,
    /// Showdown's seed for it.
    pub seed: String,
    /// How many steps its recording has.
    pub steps: usize,
    /// How it went on the engine.
    pub verdict: Verdict,
    /// The step, from 0, that the verdict is about, as in
    /// [`Outcome::step`](crate::check::Outcome::step).
    pub step: Option<usize>,
}

/// What a run found.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    /// The first battle's number that the run meant to play.
    pub first: u32,
    /// The last battle's number that it got to.
    pub last: u32,
    /// How many battles were played, including those that couldn't be checked.
    pub played: usize,
    /// How many of those the engine matched from start to end.
    pub matched: usize,
    /// The numbers from `first` to `last` that have no battle, because the harness failed.
    pub not_recorded: Vec<u32>,
    /// The battles that were recorded but couldn't be checked, by number.
    pub not_checked: Vec<NotChecked>,
    /// The battles that don't match, grouped.
    pub groups: Vec<Group>,
}

/// A battle that was recorded but couldn't be checked.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotChecked {
    /// Its number.
    pub number: u32,
    /// Why not, such as the error reading its file.
    pub reason: String,
}

/// Battles that first go wrong the same way.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Group {
    /// What they have in common, from [`first_difference::key`].
    pub key: String,
    /// How many battles.
    pub count: usize,
    /// The smallest of them.
    pub example: Example,
}

/// A battle to start from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Example {
    /// Its number.
    pub number: u32,
    /// Showdown's seed for it.
    pub seed: String,
    /// The step, from 0, where it first goes wrong, if it's in one.
    pub step: Option<usize>,
    /// How many steps it has.
    pub steps: usize,
    /// Its verdict's first line.
    pub headline: String,
    /// The rest of its verdict, if there's more.
    pub detail: Option<String>,
}

impl Report {
    /// Groups the battles played from `first` to `last`, and lists those that couldn't be
    /// checked.
    #[must_use]
    pub fn new(first: u32, last: u32, played: &[Played], not_checked: &[NotChecked]) -> Self {
        let mut grouped: BTreeMap<String, Vec<&Played>> = BTreeMap::new();
        for battle in played {
            if let Some(key) = first_difference::key(&battle.verdict) {
                grouped.entry(key).or_default().push(battle);
            }
        }
        let mut groups: Vec<Group> = grouped
            .into_iter()
            .filter_map(|(key, battles)| {
                // A battle that goes wrong outside a step ranks as step 0, as the module
                // doc says.
                let smallest = battles
                    .iter()
                    .min_by_key(|b| (b.step.unwrap_or(0), b.steps, b.number))?;
                Some(Group {
                    key,
                    count: battles.len(),
                    example: Example {
                        number: smallest.number,
                        seed: smallest.seed.clone(),
                        step: smallest.step,
                        steps: smallest.steps,
                        headline: smallest.verdict.headline(),
                        detail: smallest.verdict.detail(),
                    },
                })
            })
            .collect();
        groups.sort_by(|a, b| {
            (kind(&a.key), std::cmp::Reverse(a.count), &a.key).cmp(&(
                kind(&b.key),
                std::cmp::Reverse(b.count),
                &b.key,
            ))
        });
        let mut numbers: Vec<u32> = played
            .iter()
            .map(|b| b.number)
            .chain(not_checked.iter().map(|b| b.number))
            .collect();
        numbers.sort_unstable();
        let mut not_checked = not_checked.to_vec();
        not_checked.sort_by_key(|b| b.number);
        Self {
            first,
            last,
            played: numbers.len(),
            matched: played
                .iter()
                .filter(|b| b.verdict == Verdict::Match)
                .count(),
            not_recorded: (first..=last)
                .filter(|n| numbers.binary_search(n).is_err())
                .collect(),
            not_checked,
            groups,
        }
    }

    /// The report as JSON.
    ///
    /// # Panics
    ///
    /// Never: it has nothing JSON can't hold.
    #[must_use]
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("a report can be written") + "\n"
    }

    /// The report as markdown.
    #[must_use]
    pub fn to_markdown(&self) -> String {
        let mut md = String::from("# New random battles\n\n");
        let count = |kind| self.of_kind(kind).map(|g| g.count).sum::<usize>();
        let _ = writeln!(
            md,
            "Battles {} to {}, from `cargo xtask parity explore {} --from {}`: {} played, {} \
             match the engine, {} differ from Showdown ({}), and {} stop at something \
             unported ({}).",
            self.first,
            self.last,
            self.last - self.first + 1,
            self.first,
            self.played,
            self.matched,
            count(Kind::Mismatch),
            groups(self.of_kind(Kind::Mismatch).count()),
            count(Kind::Unported),
            groups(self.of_kind(Kind::Unported).count()),
        );
        if !self.not_recorded.is_empty() {
            let numbers: Vec<String> = self.not_recorded.iter().map(u32::to_string).collect();
            let _ = writeln!(
                md,
                "\nThe harness couldn't record {} of them, so their error is in its output: {}.",
                numbers.len(),
                numbers.join(", ")
            );
        }
        if !self.not_checked.is_empty() {
            let _ = writeln!(
                md,
                "\n{} of them couldn't be checked, so they're in no group:\n",
                self.not_checked.len()
            );
            for NotChecked { number, reason } in &self.not_checked {
                let _ = writeln!(md, "- battle {number}: {}", code(&one_line(reason)));
            }
        }
        for (kind, title) in [
            (Kind::Mismatch, "Differences from Showdown"),
            (Kind::Unported, "Unported"),
        ] {
            if self.of_kind(kind).next().is_none() {
                continue;
            }
            let _ = writeln!(md, "\n## {title}\n");
            for group in self.of_kind(kind) {
                let key = Kind::read(&group.key).map_or(group.key.as_str(), |(_, rest)| rest);
                let Example {
                    number,
                    seed,
                    headline,
                    ..
                } = &group.example;
                let battles = if group.count == 1 {
                    "battle"
                } else {
                    "battles"
                };
                let _ = writeln!(
                    md,
                    "- **{} {battles}**: {}\n  - smallest: battle {number}, seed `{seed}`: {headline}",
                    group.count,
                    code(key),
                );
            }
        }
        md.push_str(
            "\nTo look into one, save it as a scenario with `cargo xtask parity keep <number> \
             <scenario>`, then record it and view it.\n",
        );
        md
    }

    fn of_kind(&self, kind: Kind) -> impl Iterator<Item = &Group> {
        self.groups
            .iter()
            .filter(move |group| self::kind(&group.key) == kind)
    }
}

/// A number of groups, in words: `1 group` or `3 groups`.
fn groups(count: usize) -> String {
    if count == 1 {
        "1 group".to_owned()
    } else {
        format!("{count} groups")
    }
}

/// The kind of verdict a group's key is for.
fn kind(key: &str) -> Kind {
    Kind::read(key).map_or(Kind::Mismatch, |(kind, _)| kind)
}

/// Text on one line, for a list item.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Text as inline code, with enough backticks around it that one inside doesn't end it.
fn code(text: &str) -> String {
    if text.contains('`') {
        format!("`` {text} ``")
    } else {
        format!("`{text}`")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::verdict::tests::{failed, line_differs, unported};

    fn played(number: u32, steps: usize, step: Option<usize>, verdict: Verdict) -> Played {
        Played {
            number,
            seed: format!("sodium,{number:032x}"),
            steps,
            verdict,
            step,
        }
    }

    /// Two battles with the same crit missing, at different steps and on different
    /// Pokémon, one with a different line missing, two stopping at Baton Pass, and a match.
    fn battles() -> Vec<Played> {
        let crit = |step, who: &str| {
            line_differs(
                step,
                3,
                &format!("|-crit|p2a: {who}"),
                &format!("|-damage|p2a: {who}|50/100"),
            )
        };
        vec![
            played(1001, 30, Some(9), crit(9, "Arcanine")),
            played(1002, 12, None, Verdict::Match),
            played(1003, 40, Some(4), crit(4, "Snorlax")),
            played(1004, 20, Some(2), unported("move:batonpass")),
            played(1006, 10, Some(2), unported("move:batonpass")),
            played(
                1007,
                5,
                Some(1),
                line_differs(1, 1, "|-miss|p1a: Garchomp", "|-damage|p1a: Garchomp|5/9"),
            ),
        ]
    }

    #[test]
    fn battles_are_grouped_by_their_first_difference() {
        let report = Report::new(1001, 1007, &battles(), &[]);
        let summary: Vec<(&str, usize, u32)> = report
            .groups
            .iter()
            .map(|g| (g.key.as_str(), g.count, g.example.number))
            .collect();
        assert_eq!(
            summary,
            [
                (
                    "mismatch: log: showdown |-crit|<pokemon> / engine |-damage|<pokemon>|<n>",
                    2,
                    // It goes wrong sooner than 1001, though it's longer.
                    1003
                ),
                (
                    "mismatch: log: showdown |-miss|<pokemon> / engine |-damage|<pokemon>|<n>",
                    1,
                    1007
                ),
                // Both stop at step 2, so the shorter is the smaller.
                ("unported: move:batonpass", 2, 1006),
            ]
        );
        assert_eq!((report.played, report.matched), (6, 1));
        assert_eq!(report.not_recorded, [1005]);
        assert_eq!(report.groups[0].example.headline, "mismatch: step 4, log 3");
        assert_eq!(
            report.groups[0].example.seed,
            format!("sodium,{:032x}", 1003)
        );
    }

    #[test]
    fn the_report_is_the_same_whatever_order_the_battles_come_in() {
        let mut reversed = battles();
        reversed.reverse();
        let report = Report::new(1001, 1007, &battles(), &[]);
        assert_eq!(Report::new(1001, 1007, &reversed, &[]), report);
        assert_eq!(
            Report::new(1001, 1007, &reversed, &[]).to_markdown(),
            report.to_markdown()
        );
    }

    #[test]
    fn the_markdown_has_one_entry_per_group() {
        let md = Report::new(1001, 1007, &battles(), &[]).to_markdown();
        assert!(md.contains(
            "`cargo xtask parity explore 7 --from 1001`: 6 played, 1 match the engine, 3 differ \
             from Showdown (2 groups), and 2 stop at something unported (1 group)."
        ));
        assert!(md.contains("couldn't record 1 of them, so their error is in its output: 1005."));
        assert!(md.contains(
            "- **2 battles**: `log: showdown |-crit|<pokemon> / engine \
             |-damage|<pokemon>|<n>`\n  - smallest: battle 1003, seed \
             `sodium,000000000000000000000000000003eb`: mismatch: step 4, log 3"
        ));
        assert!(md.contains("## Unported\n\n- **2 battles**: `move:batonpass`"));
        let differences = md.find("## Differences").unwrap();
        assert!(differences < md.find("## Unported").unwrap());
    }

    #[test]
    fn a_battle_that_goes_wrong_outside_a_step_ranks_as_soonest() {
        // The same failure, at step 3 in a short battle and outside any step in a long one.
        let report = Report::new(
            1,
            2,
            &[
                played(1, 5, Some(3), failed(Some(3), "refused p1's move 1")),
                played(2, 50, None, failed(None, "refused p1's move 2")),
            ],
            &[],
        );
        assert_eq!(report.groups.len(), 1);
        assert_eq!(report.groups[0].count, 2);
        assert_eq!(report.groups[0].example.number, 2);
        assert_eq!(report.groups[0].example.step, None);
    }

    #[test]
    fn a_run_where_everything_matches_has_no_groups() {
        let report = Report::new(1, 1, &[played(1, 3, None, Verdict::Match)], &[]);
        assert!(report.groups.is_empty() && report.not_recorded.is_empty());
        assert!(report.not_checked.is_empty());
        let md = report.to_markdown();
        assert!(!md.contains("##"));
        assert!(md.contains("1 played, 1 match the engine, 0 differ from Showdown (0 groups)"));
    }

    #[test]
    fn battles_that_couldnt_be_checked_are_listed_apart() {
        let not_checked = [
            NotChecked {
                number: 1005,
                reason: "the check panicked: no\nway".to_owned(),
            },
            NotChecked {
                number: 1000,
                reason: "not a position such as p1a: \"p2c\" at line 1 column 193708".to_owned(),
            },
        ];
        let report = Report::new(1000, 1007, &battles(), &not_checked);
        assert_eq!((report.played, report.matched), (8, 1));
        assert_eq!(report.not_recorded, [] as [u32; 0]);
        let numbers: Vec<u32> = report.not_checked.iter().map(|b| b.number).collect();
        assert_eq!(numbers, [1000, 1005]);
        assert_eq!(
            report.groups,
            Report::new(1000, 1007, &battles(), &[]).groups
        );

        let md = report.to_markdown();
        assert!(
            md.contains(
                "\n2 of them couldn't be checked, so they're in no group:\n\n\
                 - battle 1000: `not a position such as p1a: \"p2c\" at line 1 column \
                 193708`\n- battle 1005: `the check panicked: no way`\n"
            ),
            "{md}"
        );

        let json: serde_json::Value = serde_json::from_str(&report.to_json()).unwrap();
        assert_eq!(json["not_checked"][1]["number"], 1005);
        assert_eq!(
            json["not_checked"][1]["reason"],
            "the check panicked: no\nway"
        );
    }
}
