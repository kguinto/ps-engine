//! What CI shows about battles that differ from Showdown: the text for the parity job's
//! summary, and which random battles are worth viewing.
//!
//! One bug can make hundreds of random battles differ, each in its own words, since the
//! step, the Pokémon and the numbers vary. So they're sorted into kinds by what's left
//! without those: the part that differs, and the type of the log line on each side.
//! That's a guess at which share a cause, only used to choose which to show.

use std::collections::BTreeSet;
use std::fmt::Write;

/// How many random battles to view.
const RANDOM: usize = 5;

/// How many differences to put in the summary.
const SHOWN: usize = 20;

/// A battle that differs from Showdown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mismatch {
    /// Its name, such as `attack/life-orb` or `random/0279`.
    pub name: String,
    /// The checker's description of the first difference.
    pub why: String,
}

impl Mismatch {
    /// A battle by its name, with the checker's description.
    #[must_use]
    pub fn new(name: &str, why: &str) -> Self {
        Self {
            name: name.to_owned(),
            why: why.to_owned(),
        }
    }

    /// What kind of difference it is, whatever the step, the numbers and the Pokémon.
    fn kind(&self) -> String {
        let mut lines = self.why.lines();
        let place = lines.next().unwrap_or_default();
        let mut kind: String = place.chars().filter(|c| !c.is_ascii_digit()).collect();
        for line in lines {
            let line = line.trim_start();
            let side = ["showdown:", "engine:"]
                .iter()
                .find_map(|side| line.strip_prefix(side));
            // The first difference in the state is already placed by its path, so its
            // value isn't needed. That leaves lines of the log, such as
            // `|-damage|p1a: Garchomp|...`, and rolls, such as `1 of 16, from 123`.
            let Some(value) = side.map(str::trim_start) else {
                continue;
            };
            let value = match value.strip_prefix('|') {
                Some(log) => log.split('|').next(),
                None if value.starts_with("1 of ") => value.split(',').next(),
                None if value == "(nothing)" => Some(value),
                None => None,
            };
            let _ = write!(kind, "\n{}", value.unwrap_or_default());
        }
        kind
    }
}

/// The first battle with each kind of difference, up to five.
#[must_use]
pub fn one_of_each_kind(mismatches: &[Mismatch]) -> Vec<&Mismatch> {
    let mut seen = BTreeSet::new();
    mismatches
        .iter()
        .filter(|mismatch| seen.insert(mismatch.kind()))
        .take(RANDOM)
        .collect()
}

/// The differences as Markdown, up to 20, and how many more there are of `total`.
/// `None` if there are none.
#[must_use]
pub fn summary(mismatches: &[&Mismatch], total: usize) -> Option<String> {
    if mismatches.is_empty() {
        return None;
    }
    let shown = &mismatches[..mismatches.len().min(SHOWN)];
    let mut text = "\n### What differs from Showdown\n".to_owned();
    for Mismatch { name, why } in shown {
        // Indented, so that no line of a log can end the code block.
        let _ = write!(text, "\n**{name}**\n\n");
        for line in why.lines() {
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

    fn log(name: &str, step: usize, showdown: &str, engine: &str) -> Mismatch {
        Mismatch::new(
            name,
            &format!(
                "step {step}, log 4\n              |move|p1a: A|Tackle|p2a: B\n    \
                 showdown: {showdown}\n    engine:   {engine}"
            ),
        )
    }

    #[test]
    fn battles_that_differ_the_same_way_count_once() {
        let all = [
            log("a", 2, "|-damage|p1a: A|120/150", "|-damage|p1a: A|121/150"),
            log("b", 9, "|-damage|p2b: B|3/99", "|-damage|p2b: B|1/99"),
            log("c", 2, "|-damage|p2b: B|3/99", "|-heal|p2b: B|4/99"),
            Mismatch::new(
                "d",
                "step 1, state /sides/0/hp\n    showdown: 3\n    engine:   4",
            ),
            Mismatch::new(
                "e",
                "step 5, state /sides/1/hp\n    showdown: 8\n    engine:   7",
            ),
            Mismatch::new(
                "f",
                "step 1, rolls 3\n    showdown: 1 of 16, from 9\n    engine:   1 of 24, from 9",
            ),
            Mismatch::new(
                "g",
                "step 1, rolls 8\n    showdown: 1 of 16, from 5\n    engine:   (nothing)",
            ),
        ];
        let names: Vec<_> = one_of_each_kind(&all)
            .iter()
            .map(|m| m.name.as_str())
            .collect();
        assert_eq!(names, ["a", "c", "d", "f", "g"]);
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
            .map(|n| Mismatch::new(&format!("attack/{n}"), "step 1, log 2\n```"))
            .collect();
        let all: Vec<_> = all.iter().collect();
        let text = summary(&all, 40).unwrap();
        assert_eq!(text.matches("**attack/").count(), 20);
        assert!(text.contains("\n**attack/0**\n\n    step 1, log 2\n    ```\n"));
        assert!(text.contains("And 20 more"));
        assert!(!summary(&all[..3], 3).unwrap().contains("more"));
    }
}
