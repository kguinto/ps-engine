//! What's verified: the code of effects, and of Showdown's battle engine, that the scenarios
//! the engine matches run, from `verified.json`.
//!
//! `parity/harness/src/coverage.ts` writes the file, from the scenarios that match in
//! `status.json`, in the same form as `exercised.json` but with only those
//! scenarios. So an effect is verified when its entry there is complete, as
//! [`Effect::state`] says for `exercised.json`: a scenario written to test it matches, every
//! block of its code runs in a matching scenario, and its rolls go every way they can in
//! them. Only effects that a matching scenario runs are in the file. A method of the battle
//! engine is verified when every block of it runs in a matching scenario, and an answer to
//! one of the battle engine's rolls when a matching scenario gives it. What's excluded
//! doesn't count against any of them, and random battles never count.
//!
//! The file lists the scenarios it was made from, so the check can tell when it's out of
//! date ([`Verified::out_of_date`]). In CI, the check also fails if something verified on the
//! base branch no longer is ([`Verified::lost_since`]).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use serde::{Deserialize, Serialize};

use crate::exercised::{
    Effect, EngineClass, Exercised, Progress, QuestionOutcomes, of_or_not_measured,
};

/// What the scenarios the engine matches run on Showdown.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Verified {
    /// The Showdown commit it was measured on. Empty if it wasn't measured.
    pub showdown: String,
    /// The scenarios that match, which it was measured from.
    pub scenarios: Vec<String>,
    /// The effects a matching scenario runs, such as `ability:drizzle`.
    pub effects: BTreeMap<String, Effect>,
    /// Showdown's battle engine, by class, such as `pokemon`.
    pub engine: BTreeMap<String, EngineClass>,
    /// The outcomes of the battle engine's own rolls, by question, such as `crit`.
    pub outcomes: BTreeMap<String, QuestionOutcomes>,
}

/// One line of the table that sets what's verified beside what the scenarios run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// Such as `Effects tested in full`.
    pub label: &'static str,
    /// What the scenarios run, from `exercised.json`.
    pub run: String,
    /// What's verified.
    pub verified: String,
}

impl Verified {
    /// Whether it was measured at all.
    #[must_use]
    pub fn is_measured(&self) -> bool {
        !self.showdown.is_empty()
    }

    /// Whether an effect is verified.
    #[must_use]
    pub fn effect(&self, name: &str) -> bool {
        self.effects.get(name).is_some_and(|e| e.state() == "all")
    }

    /// The effects that are verified, by name.
    #[must_use]
    pub fn effects_verified(&self) -> BTreeSet<&str> {
        let names = self.effects.keys().map(String::as_str);
        names.filter(|name| self.effect(name)).collect()
    }

    /// How many of the battle engine's methods have every block verified.
    #[must_use]
    pub fn methods_verified(&self) -> usize {
        self.engine.values().map(methods_in_full).sum()
    }

    /// Blocks of the battle engine that no matching scenario runs. A method that none runs is
    /// one.
    #[must_use]
    pub fn engine_blocks_unverified(&self) -> usize {
        self.engine.values().map(EngineClass::blocks_missed).sum()
    }

    /// How many of the answers needed of the battle engine's own rolls a matching scenario
    /// gives.
    #[must_use]
    pub fn engine_outcomes(&self) -> Progress {
        Progress::of(self.outcomes.values())
    }

    /// How it differs from the scenarios that match now, a scenario on each line, such as
    /// `turn/a matches now`. Nothing if it was made from them.
    ///
    /// `matching` is every scenario that matches. One recorded on another Showdown than this
    /// was measured on isn't measured, so `recorded_on` says which Showdown a scenario was
    /// recorded on. It's only asked about those that aren't listed here.
    pub fn out_of_date<'a>(
        &self,
        matching: impl IntoIterator<Item = &'a str>,
        recorded_on: &mut dyn FnMut(&str) -> Option<String>,
    ) -> Vec<String> {
        let listed: BTreeSet<&str> = self.scenarios.iter().map(String::as_str).collect();
        let matching: BTreeSet<&str> = matching.into_iter().collect();
        let gone = listed
            .difference(&matching)
            .map(|name| format!("{name} no longer matches"));
        let new = matching
            .difference(&listed)
            .filter(|name| recorded_on(name).is_none_or(|commit| commit == self.showdown))
            .map(|name| format!("{name} matches now"));
        gone.chain(new.collect::<Vec<_>>()).collect()
    }

    /// What was verified in `before` and isn't now, each on a line. Nothing if this wasn't
    /// measured, or if they were measured on different versions of Showdown, whose code
    /// differs.
    ///
    /// An effect or a method is compared whole. Within a method that was only partly
    /// verified, a block counts as lost if it isn't inside a block that was missed before,
    /// by where they are in the method. A block can grow or split as more of it is verified,
    /// which changes its name, so names alone can't tell. Without where they are, as in a
    /// file from before that was written, only a block with the same name was missed before.
    #[must_use]
    pub fn lost_since(&self, before: &Self) -> Vec<String> {
        if !self.is_measured() || before.showdown != self.showdown {
            return Vec::new();
        }
        let mut lost: Vec<String> = before
            .effects_verified()
            .difference(&self.effects_verified())
            .map(|name| format!("effect {name}"))
            .collect();
        for (class, now) in &self.engine {
            if let Some(then) = before.engine.get(class) {
                lost.extend(lost_in_class(class, then, now));
            }
        }
        for (question, now) in &self.outcomes {
            let then = before.outcomes.get(question);
            for answer in then.into_iter().flat_map(|then| &then.seen) {
                if !now.seen.contains(answer) {
                    lost.push(format!("the battle engine's roll {question}: {answer}"));
                }
            }
        }
        lost
    }

    /// What's verified beside what the scenarios run, a row each: the battle engine's
    /// methods, its blocks and its rolls' outcomes, and then effects, with the moves that have
    /// no function of their own apart. Those rows are `not measured` in files from before
    /// such moves were listed.
    #[must_use]
    pub fn rows(&self, exercised: &Exercised) -> Vec<Row> {
        let methods = exercised.engine_methods();
        let of = |count: usize, total: usize| format!("{count} of {total}");
        let in_full = exercised.engine.values().map(methods_in_full).sum();
        let effects = exercised.effects.len();
        let tested = exercised.effects.values();
        let tested = tested.filter(|e| e.state() == "all").count();
        let moves: Vec<_> = exercised.moves_without_functions().collect();
        let count = |test: &dyn Fn(&Effect) -> bool| moves.iter().filter(|(_, e)| test(e)).count();
        let count_verified = |test: &dyn Fn(&Effect) -> bool| {
            let verified = moves.iter().filter_map(|(name, _)| self.effects.get(*name));
            verified.filter(|e| test(e)).count()
        };
        vec![
            Row {
                label: "Battle engine methods run in full",
                run: of(in_full, methods),
                verified: of(self.methods_verified(), methods),
            },
            Row {
                label: "Battle engine blocks not run",
                run: exercised.engine_blocks_missed().to_string(),
                verified: self.engine_blocks_unverified().to_string(),
            },
            Row {
                label: "Outcomes of the battle engine's rolls",
                run: exercised.engine_outcomes().to_string(),
                verified: self.engine_outcomes().to_string(),
            },
            Row {
                label: "Effects tested in full",
                run: of(tested, effects),
                verified: of(self.effects_verified().len(), effects),
            },
            Row {
                label: "Moves without functions in a scenario",
                run: of_or_not_measured(count(&|e| e.in_a_scenario()), moves.len()),
                verified: of_or_not_measured(count_verified(&|e| e.in_a_scenario()), moves.len()),
            },
            Row {
                label: "Moves without functions tested in full",
                run: of_or_not_measured(count(&|e| e.state() == "all"), moves.len()),
                verified: of_or_not_measured(count_verified(&|e| e.state() == "all"), moves.len()),
            },
        ]
    }

    /// The section of the status page that sets what's verified beside what the scenarios
    /// run.
    #[must_use]
    pub fn to_markdown(&self, exercised: &Exercised) -> String {
        let mut page = "\n## Showdown's code\n\n\
            What the scenarios run on Showdown, and what's verified: run by scenarios that the \
            engine matches from start to end. Code that isn't counted is left out. An effect is \
            tested in full when a scenario is written to test it, and the scenarios run all of \
            its code and give every outcome of its rolls.\n\n"
            .to_owned();
        if !self.is_measured() {
            return page + "Nothing is verified yet: `verified.json` hasn't been written.\n";
        }
        page += "| | Run by a scenario | Verified |\n|---|---|---|\n";
        for row in self.rows(exercised) {
            let _ = writeln!(page, "| {} | {} | {} |", row.label, row.run, row.verified);
        }
        page
    }

    /// How this compares with an earlier version, for the comment on a pull request: what's
    /// verified before and after, and which effects started or stopped being verified.
    /// `before` is `None` if there's an earlier version that can't be read, and is read
    /// with the `exercised.json` of its time.
    #[must_use]
    pub fn comparison(&self, exercised: &Exercised, before: Option<(&Self, &Exercised)>) -> String {
        let mut page = "#### What's verified\n\n| | Before | After |\n|---|---|---|\n".to_owned();
        let earlier =
            before.map(|(verified, exercised)| (verified.is_measured(), verified.rows(exercised)));
        for (at, row) in self.rows(exercised).iter().enumerate() {
            let then = match &earlier {
                None => "couldn't be read".to_owned(),
                Some((false, _)) => "not measured".to_owned(),
                Some((true, rows)) => rows[at].verified.clone(),
            };
            let _ = writeln!(page, "| {} | {then} | {} |", row.label, row.verified);
        }
        if let Some((before, _)) = before.filter(|(before, _)| before.is_measured()) {
            let (then, now) = (before.effects_verified(), self.effects_verified());
            let list = |title: &str, names: Vec<&&str>| {
                if names.is_empty() {
                    return String::new();
                }
                let names: Vec<_> = names.iter().map(|name| format!("`{name}`")).collect();
                format!("\n**{title}:** {}\n", names.join(", "))
            };
            page += &list("Newly verified", now.difference(&then).collect());
            page += &list("No longer verified", then.difference(&now).collect());
        }
        page + "\nVerified means run by scenarios that the engine matches from start to end.\n"
    }
}

/// How many of a class's methods have every block run.
fn methods_in_full(class: &EngineClass) -> usize {
    class
        .methods
        .saturating_sub(class.not_run.len() + class.missed.len())
}

/// What of one of the battle engine's classes was verified in `then` and isn't `now`.
fn lost_in_class(class: &str, then: &EngineClass, now: &EngineClass) -> Vec<String> {
    let mut lost = Vec::new();
    let partly = now
        .missed
        .iter()
        .map(|(name, blocks)| (name, blocks.as_slice()));
    let none: &[String] = &[];
    for (method, blocks) in now.not_run.iter().map(|name| (name, none)).chain(partly) {
        if then.not_run.contains(method) {
            continue;
        }
        let Some(before) = then.missed.get(method).filter(|_| !blocks.is_empty()) else {
            // Not run at all now, or all of it was verified before.
            lost.push(format!("method {class}.{method}"));
            continue;
        };
        let (spans_then, spans_now) = (spans_of(then, method), spans_of(now, method));
        for (at, block) in blocks.iter().enumerate() {
            let missed_before = match (&spans_then, spans_now.as_ref().map(|s| s[at])) {
                (Some(then), Some((start, end))) => {
                    then.iter().any(|&(from, to)| from <= start && end <= to)
                }
                // Without where they are, only the same block can be told apart.
                _ => before.contains(block),
            };
            if !missed_before {
                lost.push(format!("block of {class}.{method}: {block}"));
            }
        }
    }
    lost
}

/// Where each of a method's missed blocks is, if that's known for all of them.
fn spans_of(class: &EngineClass, method: &str) -> Option<Vec<(usize, usize)>> {
    let read = |span: &String| {
        let (start, end) = span.split_once('-')?;
        Some((start.parse().ok()?, end.parse().ok()?))
    };
    let spans: Option<Vec<_>> = class.spans.get(method)?.iter().map(read).collect();
    spans.filter(|spans| Some(spans.len()) == class.missed.get(method).map(Vec::len))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exercised::Answer;

    /// A class of 10 methods. Each missed block is given as its code and where it is.
    fn class(not_run: &[&str], missed: &[(&str, &[(&str, &str)])]) -> EngineClass {
        let by_method = |second: bool| {
            missed
                .iter()
                .map(|(name, blocks)| {
                    let blocks = blocks
                        .iter()
                        .map(|b| if second { b.1 } else { b.0 }.to_owned())
                        .collect();
                    ((*name).to_owned(), blocks)
                })
                .collect()
        };
        EngineClass {
            methods: 10,
            not_run: not_run.iter().map(|&n| n.to_owned()).collect(),
            missed: by_method(false),
            spans: by_method(true),
        }
    }

    fn verified(engine: EngineClass, effects: &[(&str, bool)]) -> Verified {
        let effect = |&(name, tested): &(&str, bool)| {
            let effect = Effect {
                scenarios: vec!["turn/a".to_owned()],
                subject_of: if tested {
                    vec!["turn/a".to_owned()]
                } else {
                    vec![]
                },
                ..Effect::default()
            };
            (name.to_owned(), effect)
        };
        let crit = QuestionOutcomes {
            seen: vec![Answer::Yes(false)],
            missing: vec![Answer::Yes(true)],
            rule: None,
        };
        Verified {
            showdown: "abc".to_owned(),
            scenarios: vec!["turn/a".to_owned()],
            effects: effects.iter().map(effect).collect(),
            engine: BTreeMap::from([("pokemon".to_owned(), engine)]),
            outcomes: BTreeMap::from([("crit".to_owned(), crit)]),
        }
    }

    #[test]
    fn an_effect_is_verified_when_a_matching_scenario_tests_all_of_it() {
        let mut now = verified(class(&[], &[]), &[("item:a", true), ("item:b", false)]);
        assert_eq!(now.effects_verified(), BTreeSet::from(["item:a"]));
        assert!(!now.effect("item:c"));
        now.effects.get_mut("item:a").unwrap().not_run = vec!["onHit".to_owned()];
        assert!(now.effects_verified().is_empty());
    }

    #[test]
    fn methods_are_verified_when_every_block_runs() {
        let now = verified(
            class(&["getNature"], &[("heal", &[("a;", "0-2"), ("b;", "5-7")])]),
            &[],
        );
        assert_eq!(now.methods_verified(), 8);
        assert_eq!(now.engine_blocks_unverified(), 3);
        assert_eq!(now.engine_outcomes().to_string(), "1 of 2");
    }

    #[test]
    fn losing_an_effect_a_method_a_block_or_an_answer_is_found() {
        let before = verified(
            class(
                &["a"],
                &[
                    ("b", &[("x; y; z;", "10-18")]),
                    ("c", &[("return;", "40-47")]),
                ],
            ),
            &[("item:kept", true), ("item:lost", true)],
        );
        // `a` now runs in part, and `b` has less missed than before, split in two: neither
        // is lost. `c` has its block, and another with the same code, elsewhere.
        let mut now = verified(
            class(
                &["d"],
                &[
                    ("a", &[("q;", "0-2")]),
                    ("b", &[("x;", "10-12"), ("z;", "16-18")]),
                    ("c", &[("return;", "20-27"), ("return; (2)", "40-47")]),
                ],
            ),
            &[("item:kept", true), ("item:lost", false)],
        );
        now.outcomes.get_mut("crit").unwrap().seen.clear();
        assert_eq!(
            now.lost_since(&before),
            [
                "effect item:lost",
                "method pokemon.d",
                "block of pokemon.c: return;",
                "the battle engine's roll crit: false",
            ]
        );
        // A method that was partly verified and now isn't run at all is lost too.
        let mut gone = before.clone();
        let class = gone.engine.get_mut("pokemon").unwrap();
        class.not_run.push("c".to_owned());
        class.missed.remove("c");
        assert_eq!(gone.lost_since(&before), ["method pokemon.c"]);
        // On another Showdown, nothing can be compared.
        now.showdown = "def".to_owned();
        assert!(now.lost_since(&before).is_empty());
        assert!(before.lost_since(&before).is_empty());
    }

    #[test]
    fn without_spans_only_the_same_block_was_missed_before() {
        let mut before = verified(class(&[], &[("b", &[("x; y;", "0-5")])]), &[]);
        let mut now = verified(
            class(&[], &[("b", &[("x; y;", "0-5"), ("y;", "9-11")])]),
            &[],
        );
        for verified in [&mut before, &mut now] {
            verified.engine.get_mut("pokemon").unwrap().spans.clear();
        }
        assert_eq!(now.lost_since(&before), ["block of pokemon.b: y;"]);
    }

    #[test]
    fn it_is_out_of_date_when_other_scenarios_match() {
        let now = verified(class(&[], &[]), &[]);
        let mut on = |_: &str| Some("abc".to_owned());
        assert!(now.out_of_date(["turn/a"], &mut on).is_empty());
        assert_eq!(
            now.out_of_date(["turn/a", "turn/b"], &mut on),
            ["turn/b matches now"]
        );
        assert_eq!(now.out_of_date([], &mut on), ["turn/a no longer matches"]);
        // One recorded on an older Showdown isn't measured.
        let older = now.out_of_date(["turn/a", "turn/b"], &mut |_| Some("old".to_owned()));
        assert!(older.is_empty());
    }

    #[test]
    fn the_status_page_and_the_comment_set_both_side_by_side() {
        let now = verified(class(&["a"], &[]), &[("item:a", true)]);
        let exercised = Exercised {
            showdown: "abc".to_owned(),
            effects: now.effects.clone(),
            engine: BTreeMap::from([("pokemon".to_owned(), class(&[], &[]))]),
            ..Exercised::default()
        };
        let page = now.to_markdown(&exercised);
        assert!(
            page.contains("| Battle engine methods run in full | 10 of 10 | 9 of 10 |"),
            "{page}"
        );
        assert!(page.contains("| Effects tested in full | 1 of 1 | 1 of 1 |"));
        let empty = Verified::default().to_markdown(&exercised);
        assert!(empty.contains("Nothing is verified yet"));

        let comment = now.comparison(&exercised, Some((&Verified::default(), &exercised)));
        assert!(comment.contains("| Effects tested in full | not measured | 1 of 1 |"));
        assert!(!comment.contains("**"));
        let mut was = now.clone();
        was.effects.clear();
        let comment = now.comparison(&exercised, Some((&was, &exercised)));
        assert!(comment.contains("| Effects tested in full | 0 of 1 | 1 of 1 |"));
        assert!(
            comment.contains("**Newly verified:** `item:a`\n"),
            "{comment}"
        );
        assert!(
            now.comparison(&exercised, None)
                .contains("| couldn't be read |")
        );
    }

    #[test]
    fn moves_without_functions_have_rows_of_their_own() {
        // Thunderbolt has no functions in Showdown, and a matching scenario tests it.
        let now = verified(class(&[], &[]), &[("move:thunderbolt", true)]);
        let mut exercised = Exercised {
            showdown: "abc".to_owned(),
            effects: now.effects.clone(),
            ..Exercised::default()
        };
        let bulletseed = Effect::default();
        exercised
            .effects
            .insert("move:bulletseed".to_owned(), bulletseed);
        let page = now.to_markdown(&exercised);
        assert!(page.contains("| Moves without functions in a scenario | 1 of 2 | 1 of 2 |"));
        assert!(page.contains("| Moves without functions tested in full | 1 of 2 | 1 of 2 |"));
        // Files from before they were listed have none.
        let before = Exercised::default();
        let comment = now.comparison(&exercised, Some((&Verified::default(), &before)));
        assert!(
            comment.contains("| Moves without functions tested in full | not measured | 1 of 2 |")
        );
    }
}
