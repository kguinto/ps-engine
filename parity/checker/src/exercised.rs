//! Which effects' code the recorded battles run on Showdown, from
//! `parity/exercised.json`, and how that compares with an earlier version of the file.
//!
//! `parity/harness/src/coverage.ts` writes the file. It says what the battles reach, not
//! whether the engine gets it right: the engine isn't involved.

use std::collections::BTreeMap;
use std::fmt::Write;

use serde::Deserialize;

/// What the battles exercise.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Exercised {
    /// The Showdown commit it was measured on.
    pub showdown: String,
    /// How many random battles there were.
    pub random_battles: usize,
    /// Every effect with code of its own, such as `ability:drizzle`.
    pub effects: BTreeMap<String, Effect>,
}

/// How much of one effect's code ran.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Effect {
    /// How many scenarios it ran in, up to 20.
    pub scenarios: usize,
    /// How many random battles it ran in, up to 20.
    pub random: usize,
    /// Its functions that never ran.
    #[serde(default)]
    pub not_run: Vec<String>,
    /// For its other functions, the code of each block that never ran.
    #[serde(default)]
    pub missed: BTreeMap<String, Vec<String>>,
}

impl Effect {
    fn ran(&self) -> bool {
        self.scenarios + self.random > 0
    }

    /// Blocks that never ran. A function that never ran is one.
    fn blocks_missed(&self) -> usize {
        self.not_run.len() + self.missed.values().map(Vec::len).sum::<usize>()
    }
}

impl Exercised {
    /// How this compares with an earlier version, for the comment on a pull request: the
    /// numbers before and after, and which effects started or stopped being reached.
    #[must_use]
    pub fn comparison(&self, before: &Self) -> String {
        let ran = |exercised: &Self| {
            let effects = &exercised.effects;
            // The file is new, or couldn't be fetched.
            if effects.is_empty() {
                return "not measured".to_owned();
            }
            let ran = effects.values().filter(|e| e.ran()).count();
            format!("{ran} of {}", effects.len())
        };
        let missed = |exercised: &Self| {
            if exercised.effects.is_empty() {
                return "not measured".to_owned();
            }
            let blocks = exercised.effects.values().map(Effect::blocks_missed);
            blocks.sum::<usize>().to_string()
        };
        let mut page = format!(
            "\
#### What the battles exercise on Showdown

| | Before | After |
|---|---|---|
| Effects whose code ran | {} | {} |
| Blocks of their code that never ran | {} | {} |
",
            ran(before),
            ran(self),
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
            list("Newly exercised", &|before, now| !before.ran() && now.ran());
            list("No longer in any scenario", &|before, now| {
                before.scenarios > 0 && now.scenarios == 0
            });
            list("No longer in any random battle", &|before, now| {
                before.random > 0 && now.random == 0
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
                scenarios,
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
        let page = exercised(&[("a", 0, 1), ("b", 0, 0), ("c", 1, 0)]).comparison(&before);
        assert!(
            page.contains("| Effects whose code ran | 3 of 4 | 2 of 3 |"),
            "{page}"
        );
        assert!(page.contains("never ran | 8 | 6 |"));
        assert!(page.contains("**Newly exercised:** `c`\n"));
        assert!(page.contains("**No longer in any scenario:** `a`\n"));
        assert!(page.contains("**No longer in any random battle:** `b`\n"));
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
        // Leftovers is in a scenario, so if it didn't run, something is wrong.
        assert!(exercised.effects["item:leftovers"].scenarios > 0);
    }
}
