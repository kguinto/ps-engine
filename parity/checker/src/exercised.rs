//! Which effects' code the scenarios run on Showdown, from `parity/exercised.json`, and how
//! that compares with an earlier version of the file.
//!
//! `parity/harness/src/coverage.ts` writes the file. It says what the scenarios reach, not
//! whether the engine gets it right: the engine isn't involved. Random battles are counted
//! beside that but never change a total, since they run an effect by chance rather than to
//! test it.

use std::collections::BTreeMap;
use std::fmt::Write;

use serde::Deserialize;

/// What the scenarios test.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Exercised {
    /// The Showdown commit it was measured on.
    pub showdown: String,
    /// How many random battles there were.
    pub random_battles: usize,
    /// Where counting an effect's random battles stops.
    pub random_counted_to: usize,
    /// Every effect with code of its own, such as `ability:drizzle`.
    pub effects: BTreeMap<String, Effect>,
}

/// How much of one effect's code ran.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Effect {
    /// The scenarios written to test it, by name. It's in `scenarios` too.
    #[serde(default)]
    pub subject_of: Vec<String>,
    /// The scenarios it ran in, by name.
    pub scenarios: Vec<String>,
    /// How many random battles it also ran in, up to [`Exercised::random_counted_to`]. They don't count as testing it.
    pub random: usize,
    /// Its functions that no scenario runs.
    #[serde(default)]
    pub not_run: Vec<String>,
    /// For its other functions, the code of each block that no scenario runs.
    #[serde(default)]
    pub missed: BTreeMap<String, Vec<String>>,
}

impl Effect {
    /// Whether a scenario runs any of its code.
    fn in_a_scenario(&self) -> bool {
        !self.scenarios.is_empty()
    }

    /// Blocks that no scenario runs. A function that none runs is one.
    fn blocks_missed(&self) -> usize {
        self.not_run.len() + self.missed.values().map(Vec::len).sum::<usize>()
    }
}

impl Exercised {
    /// How many effects run in a scenario, such as `20 of 651`.
    fn total(&self) -> String {
        let tested = self.effects.values().filter(|e| e.in_a_scenario()).count();
        format!("{tested} of {}", self.effects.len())
    }

    /// How this compares with an earlier version, for the comment on a pull request: the
    /// numbers before and after, and which effects started or stopped being reached.
    #[must_use]
    pub fn comparison(&self, before: &Self) -> String {
        let ran = |exercised: &Self| {
            // The file is new, or couldn't be fetched.
            if exercised.effects.is_empty() {
                return "not measured".to_owned();
            }
            exercised.total()
        };
        let missed = |exercised: &Self| {
            if exercised.effects.is_empty() {
                return "not measured".to_owned();
            }
            let blocks = exercised.effects.values().map(Effect::blocks_missed);
            blocks.sum::<usize>().to_string()
        };
        let subjects = |exercised: &Self| {
            if exercised.effects.is_empty() {
                return "not measured".to_owned();
            }
            let about = exercised
                .effects
                .values()
                .filter(|e| !e.subject_of.is_empty());
            about.count().to_string()
        };
        let mut page = format!(
            "\
#### What the scenarios test

| | Before | After |
|---|---|---|
| Effects in a scenario | {} | {} |
| Effects a scenario is written to test | {} | {} |
| Blocks of their code no scenario runs | {} | {} |
",
            ran(before),
            ran(self),
            subjects(before),
            subjects(self),
            missed(before),
            missed(self),
        );
        if !before.effects.is_empty() {
            let mut list = |title: &str, changed: &dyn Fn(&Effect, &Effect) -> bool| {
                let none = Effect::default();
                let names: Vec<_> = self
                    .effects
                    .iter()
                    .filter(|(name, now)| changed(before.effects.get(*name).unwrap_or(&none), now))
                    .map(|(name, _)| format!("`{name}`"))
                    .collect();
                if !names.is_empty() {
                    writeln!(page, "\n**{title}:** {}", names.join(", "))
                        .expect("writing to a string");
                }
            };
            list("Newly in a scenario", &|before, now| {
                !before.in_a_scenario() && now.in_a_scenario()
            });
            list("No longer in any scenario", &|before, now| {
                before.in_a_scenario() && !now.in_a_scenario()
            });
        }
        page += "\nThis is what Showdown ran, not what the engine gets right. Effects verified \
                 against the engine aren't counted yet.\n";
        page
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exercised(effects: &[(&str, usize, usize)]) -> Exercised {
        let effect = |&(name, scenarios, random): &(&str, usize, usize)| {
            let effect = Effect {
                subject_of: vec![],
                scenarios: (0..scenarios).map(|n| format!("attack/{n}")).collect(),
                random,
                not_run: vec!["onStart".to_owned()],
                missed: BTreeMap::from([("onEnd".to_owned(), vec!["return;".to_owned()])]),
            };
            (name.to_owned(), effect)
        };
        Exercised {
            effects: effects.iter().map(effect).collect(),
            ..Exercised::default()
        }
    }

    #[test]
    fn a_comparison_shows_what_was_gained_and_lost() {
        let before = exercised(&[("a", 1, 1), ("b", 0, 1), ("c", 0, 0), ("gone", 1, 1)]);
        let mut now = exercised(&[("a", 0, 1), ("b", 0, 0), ("c", 1, 0)]);
        let c = now.effects.get_mut("c").unwrap();
        c.subject_of = c.scenarios.clone();
        let page = now.comparison(&before);
        assert!(page.contains("| Effects a scenario is written to test | 0 | 1 |"));
        assert!(
            page.contains("| Effects in a scenario | 2 of 4 | 1 of 3 |"),
            "{page}"
        );
        assert!(page.contains("no scenario runs | 8 | 6 |"));
        assert!(page.contains("**Newly in a scenario:** `c`\n"));
        assert!(page.contains("**No longer in any scenario:** `a`\n"));
        // Only a random battle ran it, so losing that says nothing.
        assert!(!page.contains("`b`"));
    }

    #[test]
    fn with_nothing_to_compare_with_it_lists_nothing() {
        let page = exercised(&[("a", 1, 1)]).comparison(&Exercised::default());
        assert!(page.contains("| not measured | 1 of 1 |"), "{page}");
        assert!(!page.contains("**"));
    }

    #[test]
    fn the_file_in_the_repo_can_be_read() {
        let text = include_str!("../../exercised.json");
        let exercised: Exercised = serde_json::from_str(text).unwrap();
        // Leftovers is what this scenario is for, so if it didn't run, something is wrong.
        let leftovers = &exercised.effects["item:leftovers"];
        let scenario = "turn/leftovers-fastest-first".to_owned();
        assert!(leftovers.subject_of.contains(&scenario));
    }
}
