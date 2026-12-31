//! Which code of effects, and of Showdown's battle engine, the scenarios run, from
//! `exercised.json`, and how that compares with an earlier version of the file.
//! `coverage.rs` puts it together with the rest of what the site's pages show.
//!
//! `parity/harness/src/coverage.ts` writes the file. It says what the scenarios reach, not
//! whether the engine gets it right: the engine isn't involved. Random battles are counted
//! beside that but never change a total, since they run an effect by chance rather than to
//! test it.
//!
//! An effect that rolls also has the outcomes of its rolls: for each question, the answers seen
//! in a scenario and those possible but never seen. The battle engine's own rolls, such as
//! crits and the damage roll, are counted once for the whole engine.
//!
//! Every move in ps-data is listed, including those with no function of their own in Showdown,
//! such as Thunderbolt, which only their data describes. Such a move counts as run when
//! Showdown uses it, and the rolls its data makes, such as its side effects' chances, are its
//! outcomes as well as the engine's. Whether a move has functions is whether the engine's list
//! of effects with code (`ps_engine::effects_with_code`) has it. A file from before they were
//! listed has none of them, which the comparison says.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

pub use parity_files::Answer;
use serde::{Deserialize, Serialize};

/// What the scenarios test.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Exercised {
    /// The Showdown commit it was measured on.
    pub showdown: String,
    /// How many random battles there were.
    pub random_battles: usize,
    /// Where counting an effect's random battles stops.
    pub random_counted_to: usize,
    /// Every effect that's counted, such as `ability:drizzle`: those with code of their own,
    /// and the abilities, items and moves in ps-data without any.
    pub effects: BTreeMap<String, Effect>,
    /// Showdown's battle engine, by class, such as `pokemon`. Empty in a file from before it
    /// was measured.
    #[serde(default)]
    pub engine: BTreeMap<String, EngineClass>,
    /// The outcomes of the battle engine's own rolls, by question, such as `crit`. Empty in a
    /// file from before they were measured.
    #[serde(default)]
    pub outcomes: BTreeMap<String, QuestionOutcomes>,
}

/// How many answers to a question count as seeing all of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Rule {
    /// Two different answers, for a question with too many to see them all.
    Two,
}

/// Which ways the rolls asking one question have gone in a scenario.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuestionOutcomes {
    /// The answers a scenario gave.
    pub seen: Vec<Answer>,
    /// Answers possible but never seen in a scenario.
    #[serde(default)]
    pub missing: Vec<Answer>,
    /// Left out when every answer is needed.
    #[serde(default)]
    pub rule: Option<Rule>,
}

impl QuestionOutcomes {
    /// How many answers a scenario has to give, and how many of those it has: every possible
    /// one, or two different ones under [`Rule::Two`].
    #[must_use]
    pub fn needed(&self) -> Progress {
        match self.rule {
            None => Progress {
                seen: self.seen.len(),
                needed: self.seen.len() + self.missing.len(),
            },
            Some(Rule::Two) => Progress {
                seen: self.seen.len().min(2),
                needed: 2,
            },
        }
    }
}

/// How many of the answers that are needed a scenario has given.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    /// Those given.
    pub seen: usize,
    /// Those needed.
    pub needed: usize,
}

impl Progress {
    /// The progress of several questions together.
    #[must_use]
    pub fn of<'a>(questions: impl IntoIterator<Item = &'a QuestionOutcomes>) -> Self {
        questions
            .into_iter()
            .map(QuestionOutcomes::needed)
            .fold(Self::default(), |a, b| Self {
                seen: a.seen + b.seen,
                needed: a.needed + b.needed,
            })
    }
}

impl std::fmt::Display for Progress {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} of {}", self.seen, self.needed)
    }
}

/// How much of one of the battle engine's classes ran.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EngineClass {
    /// How many methods it has, excluded ones too.
    pub methods: usize,
    /// Its methods that no scenario runs.
    #[serde(default)]
    pub not_run: Vec<String>,
    /// For its other methods, the code of each block that no scenario runs.
    #[serde(default)]
    pub missed: BTreeMap<String, Vec<String>>,
    /// Where each block in `missed` is, by method, as `start-end` in characters from the
    /// start of the method, in the same order. Only `verified.json` has them.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub spans: BTreeMap<String, Vec<String>>,
}

impl EngineClass {
    /// Blocks that no scenario runs. A method that none runs is one.
    #[must_use]
    pub fn blocks_missed(&self) -> usize {
        self.not_run.len() + self.missed.values().map(Vec::len).sum::<usize>()
    }
}

/// How much of one effect's code ran.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Effect {
    /// The scenarios written to test it, by name. It's in `scenarios` too.
    #[serde(default)]
    pub subject_of: Vec<String>,
    /// The scenarios it ran in, by name.
    pub scenarios: Vec<String>,
    /// How many random battles it also ran in, up to [`Exercised::random_counted_to`]. They don't count as testing it.
    /// `verified.json` leaves it out.
    #[serde(default)]
    pub random: usize,
    /// Its functions that no scenario runs.
    #[serde(default)]
    pub not_run: Vec<String>,
    /// For its other functions, the code of each block that no scenario runs.
    #[serde(default)]
    pub missed: BTreeMap<String, Vec<String>>,
    /// The outcomes of its own rolls, by question, such as `turns`. Empty if it doesn't roll.
    #[serde(default)]
    pub outcomes: BTreeMap<String, QuestionOutcomes>,
}

impl Effect {
    /// Whether a scenario runs any of its code.
    #[must_use]
    pub fn in_a_scenario(&self) -> bool {
        !self.scenarios.is_empty()
    }

    /// How well scenarios test it: `none` runs it, one only `runs` it, one is written to test
    /// it but they miss some of its code or of its rolls' outcomes (`partly`), or they run
    /// `all` of its code and see every outcome.
    #[must_use]
    pub fn state(&self) -> &'static str {
        match (self.subject_of.is_empty(), self.missed_anything()) {
            _ if !self.in_a_scenario() => "none",
            (true, _) => "runs",
            (false, false) => "all",
            (false, true) => "partly",
        }
    }

    /// Whether scenarios miss any of its code, or any outcome of its rolls.
    #[must_use]
    pub fn missed_anything(&self) -> bool {
        self.blocks_missed() > 0 || self.outcomes_missing() > 0
    }

    /// Blocks that no scenario runs. A function that none runs is one.
    #[must_use]
    pub fn blocks_missed(&self) -> usize {
        self.not_run.len() + self.missed.values().map(Vec::len).sum::<usize>()
    }

    /// Answers to its rolls that are possible but that no scenario gives.
    #[must_use]
    pub fn outcomes_missing(&self) -> usize {
        self.outcomes.values().map(|o| o.missing.len()).sum()
    }
}

/// The effects whose code ran in one battle.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EffectsIn<'a> {
    /// Those it's written to test.
    pub subjects: Vec<&'a str>,
    /// The rest, which are only there.
    pub others: Vec<&'a str>,
}

impl Exercised {
    /// The effects whose code ran in a scenario. For a random battle, which the file only
    /// counts, there are none.
    #[must_use]
    pub fn effects_in(&self, scenario: &str) -> EffectsIn<'_> {
        let named = |names: &[String]| names.iter().any(|name| name == scenario);
        let mut found = EffectsIn::default();
        for (name, effect) in &self.effects {
            if named(&effect.subject_of) {
                found.subjects.push(name);
            } else if named(&effect.scenarios) {
                found.others.push(name);
            }
        }
        found
    }

    /// Blocks of the battle engine that no scenario runs.
    #[must_use]
    pub fn engine_blocks_missed(&self) -> usize {
        self.engine.values().map(EngineClass::blocks_missed).sum()
    }

    /// How many methods the battle engine has, excluded ones too.
    #[must_use]
    pub fn engine_methods(&self) -> usize {
        self.engine.values().map(|class| class.methods).sum()
    }

    /// The battle engine's methods that no scenario runs.
    #[must_use]
    pub fn engine_methods_not_run(&self) -> usize {
        self.engine.values().map(|class| class.not_run.len()).sum()
    }

    /// The battle engine's methods that scenarios run, but with some blocks missed.
    #[must_use]
    pub fn engine_methods_partly_run(&self) -> usize {
        self.engine.values().map(|class| class.missed.len()).sum()
    }

    /// Blocks of effects' code that no scenario runs.
    #[must_use]
    pub fn effect_blocks_missed(&self) -> usize {
        self.effects.values().map(Effect::blocks_missed).sum()
    }

    /// Answers to effects' rolls that are possible but that no scenario gives.
    #[must_use]
    pub fn effect_outcomes_missing(&self) -> usize {
        self.effects.values().map(Effect::outcomes_missing).sum()
    }

    /// Answers to the battle engine's own rolls that are possible but never given.
    #[must_use]
    pub fn engine_outcomes_missing(&self) -> usize {
        self.outcomes.values().map(|o| o.missing.len()).sum()
    }

    /// How many of the outcomes needed of effects' rolls a scenario gives.
    #[must_use]
    pub fn effect_outcomes(&self) -> Progress {
        Progress::of(self.effects.values().flat_map(|e| e.outcomes.values()))
    }

    /// How many of the outcomes needed of the battle engine's own rolls are given.
    #[must_use]
    pub fn engine_outcomes(&self) -> Progress {
        Progress::of(self.outcomes.values())
    }

    /// How many effects run in a scenario, such as `20 of 651`.
    #[must_use]
    pub fn total(&self) -> String {
        let tested = self.effects.values().filter(|e| e.in_a_scenario()).count();
        format!("{tested} of {}", self.effects.len())
    }

    /// The moves with no function of their own in Showdown, such as `move:thunderbolt`. None in
    /// a file from before they were listed.
    pub fn moves_without_functions(&self) -> impl Iterator<Item = (&str, &Effect)> {
        let with_code: BTreeSet<&str> = ps_engine::effects_with_code()
            .map(|(effect, _)| effect)
            .collect();
        self.effects
            .iter()
            .map(|(name, effect)| (name.as_str(), effect))
            .filter(move |(name, _)| name.starts_with("move:") && !with_code.contains(name))
    }

    /// How many moves with no function of their own run in a scenario, such as `180 of 290`,
    /// or `not measured` in a file from before they were listed.
    #[must_use]
    pub fn moves_without_functions_total(&self) -> String {
        let moves: Vec<_> = self.moves_without_functions().collect();
        let run = moves.iter().filter(|(_, e)| e.in_a_scenario()).count();
        of_or_not_measured(run, moves.len())
    }

    /// How this compares with an earlier version, for the comment on a pull request: the
    /// numbers before and after, and which effects started or stopped being reached.
    ///
    /// `before` is `None` if there's an earlier version that can't be read, which the comment
    /// says. One with no effects is taken for there being none.
    #[must_use]
    pub fn comparison(&self, before: Option<&Self>) -> String {
        let cell = |exercised: Option<&Self>, number: &dyn Fn(&Self) -> String| match exercised {
            None => "couldn't be read".to_owned(),
            Some(exercised) if exercised.effects.is_empty() => "not measured".to_owned(),
            Some(exercised) => number(exercised),
        };
        let missed = |exercised: &Self| exercised.effect_blocks_missed().to_string();
        let engine = |exercised: &Self| {
            if exercised.engine.is_empty() {
                return "not measured".to_owned();
            }
            exercised.engine_blocks_missed().to_string()
        };
        let outcomes = |progress: fn(&Self) -> Progress| {
            move |exercised: &Self| {
                let measured = exercised.effects.values().any(|e| !e.outcomes.is_empty());
                if measured {
                    progress(exercised).to_string()
                } else {
                    "not measured".to_owned()
                }
            }
        };
        let (effect_outcomes, engine_outcomes) = (
            outcomes(Self::effect_outcomes),
            outcomes(Self::engine_outcomes),
        );
        let without_functions = |exercised: &Self| exercised.moves_without_functions_total();
        let subjects = |exercised: &Self| {
            let effects = exercised.effects.values();
            let about = effects.filter(|e| !e.subject_of.is_empty());
            about.count().to_string()
        };
        let mut page = format!(
            "\
#### What the scenarios test

| | Before | After |
|---|---|---|
| Effects in a scenario | {} | {} |
| &emsp;Moves without functions | {} | {} |
| Effects a scenario is written to test | {} | {} |
| Blocks of their code no scenario runs | {} | {} |
| Blocks of the battle engine no scenario runs | {} | {} |
| Outcomes of effects' rolls a scenario gives | {} | {} |
| Outcomes of the battle engine's rolls given | {} | {} |
",
            cell(before, &Self::total),
            cell(Some(self), &Self::total),
            cell(before, &without_functions),
            cell(Some(self), &without_functions),
            cell(before, &subjects),
            cell(Some(self), &subjects),
            cell(before, &missed),
            cell(Some(self), &missed),
            cell(before, &engine),
            cell(Some(self), &engine),
            cell(before, &effect_outcomes),
            cell(Some(self), &effect_outcomes),
            cell(before, &engine_outcomes),
            cell(Some(self), &engine_outcomes),
        );
        if let Some(before) = before.filter(|before| !before.effects.is_empty()) {
            // Only effects that were counted before: one that's newly counted, as every move
            // without functions was once, would make a long list that says nothing changed.
            let mut list = |title: &str, changed: &dyn Fn(&Effect, &Effect) -> bool| {
                let names: Vec<_> = self
                    .effects
                    .iter()
                    .filter(|(name, now)| {
                        before.effects.get(*name).is_some_and(|b| changed(b, now))
                    })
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
            let new: Vec<_> = self
                .effects
                .iter()
                .filter(|(name, _)| !before.effects.contains_key(*name))
                .collect();
            if !new.is_empty() {
                let run = new.iter().filter(|(_, e)| e.in_a_scenario()).count();
                let effects = if new.len() == 1 { "effect" } else { "effects" };
                writeln!(
                    page,
                    "\n**Newly counted:** {} {effects}, {run} of them in a scenario",
                    new.len()
                )
                .expect("writing to a string");
            }
        }
        page += "\nThis is what Showdown ran, not what the engine gets right: that's what's \
                 verified.\n";
        page
    }
}

/// `count of total`, or `not measured` if there's nothing to count.
#[must_use]
pub fn of_or_not_measured(count: usize, total: usize) -> String {
    if total == 0 {
        "not measured".to_owned()
    } else {
        format!("{count} of {total}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coverage::tests::coverage;

    fn exercised(effects: &[(&str, usize, usize)]) -> Exercised {
        let effect = |&(name, scenarios, random): &(&str, usize, usize)| {
            let effect = Effect {
                subject_of: vec![],
                scenarios: (0..scenarios).map(|n| format!("attack/{n}")).collect(),
                random,
                not_run: vec!["onStart".to_owned()],
                missed: BTreeMap::from([("onEnd".to_owned(), vec!["return;".to_owned()])]),
                outcomes: BTreeMap::new(),
            };
            (name.to_owned(), effect)
        };
        Exercised {
            effects: effects.iter().map(effect).collect(),
            ..Exercised::default()
        }
    }

    #[test]
    fn outcomes_are_read_with_what_is_missing() {
        let effect: Effect = serde_json::from_str(
            r#"{"scenarios": [], "random": 0, "outcomes": {
                "turns": {"seen": [2], "missing": [3]},
                "move": {"seen": ["tackle"], "missing": ["ember", "growl"], "rule": "two"},
                "focusband": {"seen": [false, true]}
            }}"#,
        )
        .unwrap();
        assert_eq!(effect.outcomes_missing(), 3);
        assert_eq!(effect.outcomes["turns"].seen, [Answer::Number(2)]);
        assert_eq!(effect.outcomes["move"].rule, Some(Rule::Two));
        assert_eq!(effect.outcomes["focusband"].seen[1], Answer::Yes(true));
    }

    #[test]
    fn a_tested_effect_with_an_outcome_missing_is_only_partly_tested() {
        let mut effect = Effect {
            subject_of: vec!["item/a".to_owned()],
            scenarios: vec!["item/a".to_owned()],
            ..Effect::default()
        };
        assert_eq!(effect.state(), "all");
        let focusband = QuestionOutcomes {
            seen: vec![Answer::Yes(true)],
            missing: vec![Answer::Yes(false)],
            rule: None,
        };
        effect.outcomes = BTreeMap::from([("focusband".to_owned(), focusband)]);
        assert_eq!(effect.state(), "partly");
        effect
            .outcomes
            .get_mut("focusband")
            .unwrap()
            .missing
            .clear();
        assert_eq!(effect.state(), "all");
    }

    #[test]
    fn a_comparison_shows_what_was_gained_and_lost() {
        let before = exercised(&[("a", 1, 1), ("b", 0, 1), ("c", 0, 0), ("gone", 1, 1)]);
        let mut now = exercised(&[("a", 0, 1), ("b", 0, 0), ("c", 1, 0)]);
        let c = now.effects.get_mut("c").unwrap();
        c.subject_of = c.scenarios.clone();
        now.engine = coverage().exercised.engine;
        let page = now.comparison(Some(&before));
        assert!(page.contains("| Effects a scenario is written to test | 0 | 1 |"));
        assert!(
            page.contains("| Effects in a scenario | 2 of 4 | 1 of 3 |"),
            "{page}"
        );
        assert!(page.contains("no scenario runs | 8 | 6 |"));
        assert!(page.contains("battle engine no scenario runs | not measured | 2 |"));
        assert!(page.contains("**Newly in a scenario:** `c`\n"));
        assert!(page.contains("**No longer in any scenario:** `a`\n"));
        // Only a random battle ran it, so losing that says nothing.
        assert!(!page.contains("`b`"));
    }

    #[test]
    fn with_nothing_to_compare_with_it_lists_nothing() {
        let page = exercised(&[("a", 1, 1)]).comparison(Some(&Exercised::default()));
        assert!(page.contains("| not measured | 1 of 1 |"), "{page}");
        assert!(!page.contains("**"));
        // An earlier version that's there but can't be read isn't the same.
        let mut now = exercised(&[("a", 1, 1)]);
        now.engine = coverage().exercised.engine;
        let crit = QuestionOutcomes {
            seen: vec![Answer::Yes(false)],
            missing: vec![Answer::Yes(true)],
            rule: None,
        };
        now.effects.get_mut("a").unwrap().outcomes = BTreeMap::from([("crit".to_owned(), crit)]);
        let page = now.comparison(None);
        assert!(page.contains("| couldn't be read | 1 of 1 |"), "{page}");
        assert!(page.contains("rolls a scenario gives | couldn't be read | 1 of 2 |"));
        assert!(page.contains("rolls given | couldn't be read | 0 of 0 |"));
        // It has no moves without functions, as a file from before they were listed.
        let moves = "| &emsp;Moves without functions | couldn't be read | not measured |\n";
        assert!(page.contains(moves), "{page}");
        let page = page.replace(moves, "");
        assert!(!page.contains("not measured") && !page.contains("**"));
    }

    #[test]
    fn moves_without_functions_are_counted_apart_and_newly_counted_ones_not_listed() {
        // Thunderbolt and Bullet Seed have no functions in Showdown; Protect has.
        let before = exercised(&[("move:protect", 1, 0)]);
        let now = exercised(&[
            ("move:protect", 1, 0),
            ("move:thunderbolt", 1, 0),
            ("move:bulletseed", 0, 0),
        ]);
        let names: Vec<_> = now
            .moves_without_functions()
            .map(|(name, _)| name)
            .collect();
        assert_eq!(names, ["move:bulletseed", "move:thunderbolt"]);
        assert_eq!(now.moves_without_functions_total(), "1 of 2");
        assert_eq!(before.moves_without_functions_total(), "not measured");
        let page = now.comparison(Some(&before));
        assert!(page.contains("| &emsp;Moves without functions | not measured | 1 of 2 |"));
        assert!(page.contains("**Newly counted:** 2 effects, 1 of them in a scenario\n"));
        assert!(!page.contains("Newly in a scenario"), "{page}");
    }
}
