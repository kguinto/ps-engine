//! What CI shows about battles that differ from Showdown: the text for the parity job's
//! summary, and which random battles are worth viewing.
//!
//! One bug can make hundreds of random battles differ, each in its own words, since the
//! step, the Pokémon and the numbers vary. So they're sorted into kinds by what's left
//! without those: the part that differs, and the type of the log line on each side.
//! That's a guess at which share a cause, only used to choose which to show.

use std::collections::BTreeSet;
use std::fmt::Write;

use crate::recording::Roll;
use crate::verdict::{Difference, Failure, Mismatch, Part, Place, Value};

/// How many random battles to view.
const RANDOM: usize = 5;

/// How many differences to put in the summary.
const SHOWN: usize = 20;

/// A battle that doesn't match Showdown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Differing {
    /// Its name, such as `attack/life-orb` or `random/0279`.
    pub name: String,
    /// What the checker found.
    pub mismatch: Mismatch,
}

impl Differing {
    /// What kind of difference it is, whatever the step, the numbers and the Pokémon.
    fn kind(&self) -> [String; 4] {
        let Difference {
            place,
            showdown,
            engine,
            ..
        } = match &self.mismatch {
            Mismatch::Difference(difference) => difference,
            Mismatch::Failure(Failure { step, why }) => {
                let place = if step.is_some() {
                    "in a step"
                } else {
                    "outside"
                };
                return [
                    place.to_owned(),
                    without_digits(why),
                    String::new(),
                    String::new(),
                ];
            }
        };
        let (part, path) = match place {
            Place::Setup { path, .. } => ("setup", path.as_str()),
            Place::Step { part, .. } => match part {
                Part::Roll(_) => ("roll", ""),
                Part::Tie(name) => ("tie", name.as_str()),
                Part::Line(_) => ("line", ""),
                Part::Requests(path) => ("requests", path.as_str()),
                Part::State(path) => ("state", path.as_str()),
                Part::Refusal(_) => ("refusal", ""),
                Part::RefusalRequest(_, path) => ("refusal request", path.as_str()),
            },
        };
        let side = |value: &Value| match value {
            Value::Nothing => "nothing".to_owned(),
            Value::Roll(Roll(possible, _)) => possible.to_string(),
            // A line of the log is `|-damage|p1a: Garchomp|...`. Anything else is already
            // placed by its path, so its value isn't needed.
            Value::Text(text) => {
                let line = text.strip_prefix('|').unwrap_or_default();
                format!("|{}", line.split('|').next().unwrap_or_default())
            }
        };
        [
            part.to_owned(),
            without_digits(path),
            side(showdown),
            side(engine),
        ]
    }
}

fn without_digits(text: &str) -> String {
    text.chars().filter(|c| !c.is_ascii_digit()).collect()
}

/// The first battle with each kind of difference, up to five.
#[must_use]
pub fn one_of_each_kind(battles: &[Differing]) -> Vec<&Differing> {
    let mut seen = BTreeSet::new();
    battles
        .iter()
        .filter(|battle| seen.insert(battle.kind()))
        .take(RANDOM)
        .collect()
}

/// The differences as Markdown, up to 20, and how many more there are of `total`.
/// `None` if there are none.
#[must_use]
pub fn summary(battles: &[&Differing], total: usize) -> Option<String> {
    if battles.is_empty() {
        return None;
    }
    let shown = &battles[..battles.len().min(SHOWN)];
    let mut text = "\n### What differs from Showdown\n".to_owned();
    for Differing { name, mismatch } in shown {
        // Indented, so that no line of a log can end the code block.
        let _ = write!(text, "\n**{name}**\n\n");
        for line in mismatch.to_string().lines() {
            let _ = writeln!(text, "    {line}");
        }
    }
    if total > shown.len() {
        let _ = write!(
            text,
            "\nAnd {} more, which the check's log lists.\n",
            total - shown.len()
        );
    }
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::verdict::Verdict;
    use crate::verdict::tests::{failed, line_differs};

    fn battle(name: &str, verdict: Verdict) -> Differing {
        let Verdict::Mismatch(mismatch) = verdict else {
            panic!("{verdict} isn't a mismatch");
        };
        Differing {
            name: name.to_owned(),
            mismatch,
        }
    }

    fn log(name: &str, step: usize, showdown: &str, engine: &str) -> Differing {
        battle(name, line_differs(step, 4, showdown, engine))
    }

    fn differs(name: &str, index: usize, part: Part, showdown: Value, engine: Value) -> Differing {
        let mismatch = Mismatch::Difference(Difference {
            place: Place::Step { index, part },
            showdown,
            engine,
            before: vec![],
        });
        battle(name, Verdict::Mismatch(mismatch))
    }

    #[test]
    fn battles_that_differ_the_same_way_count_once() {
        let state = |path: &str| Part::State(path.to_owned());
        let text = |text: &str| Value::Text(text.to_owned());
        let roll = |possible, number| Value::Roll(Roll(possible, number));
        let all = [
            log("a", 2, "|-damage|p1a: A|120/150", "|-damage|p1a: A|121/150"),
            log("b", 9, "|-damage|p2b: B|3/99", "|-damage|p2b: B|1/99"),
            log("c", 2, "|-damage|p2b: B|3/99", "|-heal|p2b: B|4/99"),
            differs("d", 1, state("/sides/0/hp"), text("3"), text("4")),
            differs("e", 5, state("/sides/1/hp"), text("8"), text("7")),
            differs("f", 1, Part::Roll(3), roll(16, 9), roll(24, 9)),
            differs("g", 1, Part::Roll(8), roll(16, 5), Value::Nothing),
            differs("h", 4, Part::Roll(1), roll(16, 2), roll(24, 7)),
        ];
        let names: Vec<_> = one_of_each_kind(&all)
            .iter()
            .map(|m| m.name.as_str())
            .collect();
        assert_eq!(names, ["a", "c", "d", "f", "g"]);
    }

    #[test]
    fn failures_are_told_apart_by_what_went_wrong() {
        let all = [
            battle("a", failed(Some(2), "invalid choice: move 5")),
            battle("b", failed(Some(7), "invalid choice: move 6")),
            battle("c", failed(Some(2), "the list of numbers ran out")),
            battle("d", failed(None, "the engine can't set it up")),
        ];
        let kinds = one_of_each_kind(&all);
        let names: Vec<_> = kinds.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(names, ["a", "c", "d"]);
    }

    #[test]
    fn at_most_five_random_battles_are_chosen() {
        let all: Vec<_> = ('a'..='h')
            .map(|c| log("x", 1, &format!("|{c}|"), "|z|"))
            .collect();
        assert_eq!(one_of_each_kind(&all).len(), 5);
    }

    #[test]
    fn the_summary_shows_twenty_and_counts_the_rest() {
        assert_eq!(summary(&[], 0), None);
        let all: Vec<_> = (0..25)
            .map(|n| battle(&format!("attack/{n}"), failed(Some(1), "it broke\n```")))
            .collect();
        let all: Vec<_> = all.iter().collect();
        let text = summary(&all, 40).unwrap();
        assert_eq!(text.matches("**attack/").count(), 20);
        assert!(text.contains("\n**attack/0**\n\n    step 1: it broke\n    ```\n"));
        assert!(text.contains("And 20 more"));
        assert!(!summary(&all[..3], 3).unwrap().contains("more"));
    }
}
