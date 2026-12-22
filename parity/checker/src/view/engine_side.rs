//! The engine's side of a step in a view: its own log, its trace placed beside
//! Showdown's lines, and each of its damage calculations set against Showdown's of the
//! same hit, to find the first step that differs. `view/text.rs` and
//! `view/step_html.rs` draw them.
//!
//! The engine's events are placed by its own log. Where that differs from Showdown's,
//! `view/log_diff.rs` lines the two up, and an event goes before the Showdown line its
//! engine line is paired with.

use std::fmt::Write;

use super::{EngineStep, Row, StepView, log_diff, modifier, roll_value, text};
use crate::engine_events::{EngineEvent, RollFrom};
use crate::trace::{CalculationStep, DamageTrace};

impl StepView {
    /// The engine's log of the step, if it finished it.
    #[must_use]
    pub fn engine_log(&self) -> Option<Vec<&str>> {
        match &self.engine {
            EngineStep::Played => Some(self.showdown_log()),
            EngineStep::Stopped { log, .. } => log
                .as_ref()
                .map(|log| log.iter().map(String::as_str).collect()),
            EngineStep::NotReached => None,
        }
    }

    /// Showdown's log of the step.
    #[must_use]
    pub fn showdown_log(&self) -> Vec<&str> {
        self.rows
            .iter()
            .filter_map(|row| match row {
                Row::Line { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect()
    }

    /// For each of the engine's damage calculations, in order, the first of its steps that
    /// differs from Showdown's calculation of the same hit, if one does: its place in the
    /// engine's steps, and Showdown's step of the same name. Calculations are paired in
    /// order, and steps by name, in order; a step only one side has isn't a difference.
    #[must_use]
    pub fn damage_differences(&self) -> Vec<Option<(usize, &CalculationStep)>> {
        let mut showdown = self.rows.iter().filter_map(|row| match row {
            Row::Damage { trace } => Some(trace),
            _ => None,
        });
        self.engine_trace
            .iter()
            .filter_map(|event| match event {
                EngineEvent::Damage { trace, .. } => Some(trace),
                _ => None,
            })
            .map(|engine| first_difference(engine, showdown.next()?))
            .collect()
    }

    /// The engine's trace, each event with how many of Showdown's lines come before it:
    /// where it goes beside Showdown's log, by how the two logs line up.
    #[must_use]
    pub fn engine_trace_by_showdown_line(&self) -> Vec<(usize, &EngineEvent)> {
        let showdown = self.showdown_log();
        let Some(engine) = self.engine_log() else {
            return Vec::new();
        };
        let pairs = log_diff::pair_up(&showdown, &engine);
        let before = |at: usize| {
            pairs
                .iter()
                .position(|pair| pair.engine == Some(at))
                .map_or(showdown.len(), |place| {
                    pairs[..place]
                        .iter()
                        .filter(|pair| pair.showdown.is_some())
                        .count()
                })
        };
        self.engine_trace
            .iter()
            .map(|event| (before(event.at()), event))
            .collect()
    }
}

/// One event of the engine's trace in a few words.
#[must_use]
pub fn engine_event(event: &EngineEvent) -> String {
    match event {
        EngineEvent::Handler {
            effect,
            holder,
            handler,
            ..
        } => format!(
            "{effect} ({}) {handler}",
            holder.as_deref().unwrap_or("field")
        ),
        EngineEvent::Change { text, .. } => text.clone(),
        EngineEvent::Damage { trace, .. } => text::damage_summary(trace),
        EngineEvent::Roll {
            id,
            value,
            from,
            numbers,
            ..
        } => {
            let from = match from {
                RollFrom::Drawn => {
                    let numbers: Vec<_> = numbers.iter().map(ToString::to_string).collect();
                    format!("drawn: {}", numbers.join(", "))
                }
                RollFrom::Chosen => "given by name".to_owned(),
                RollFrom::Likeliest => "the likeliest".to_owned(),
            };
            format!("{id} = {} ({from})", roll_value(value))
        }
    }
}

/// The first step of the engine's damage calculation that differs from Showdown's step
/// of the same name, with Showdown's.
fn first_difference<'a>(
    engine: &DamageTrace,
    showdown: &'a DamageTrace,
) -> Option<(usize, &'a CalculationStep)> {
    let mut used = vec![false; showdown.steps.len()];
    for (place, step) in engine.steps.iter().enumerate() {
        let Some(theirs) =
            (0..showdown.steps.len()).find(|&i| !used[i] && showdown.steps[i].name == step.name)
        else {
            continue;
        };
        used[theirs] = true;
        let theirs_step = &showdown.steps[theirs];
        let number =
            |value: Option<&serde_json::Number>| value.and_then(serde_json::Number::as_f64);
        let same = number(step.from.as_ref()) == number(theirs_step.from.as_ref())
            && step.to.as_f64() == theirs_step.to.as_f64()
            && step.modifier.unwrap_or(4096) == theirs_step.modifier.unwrap_or(4096)
            && step.stage.unwrap_or(0) == theirs_step.stage.unwrap_or(0);
        if !same {
            return Some((place, theirs_step));
        }
    }
    None
}

/// What kind of event of the engine's trace it is, as a tag: `handler`, `change` or
/// `roll`.
#[must_use]
pub const fn engine_event_kind(event: &EngineEvent) -> &'static str {
    match event {
        EngineEvent::Handler { .. } => "handler",
        EngineEvent::Change { .. } => "change",
        EngineEvent::Damage { .. } => "damage",
        EngineEvent::Roll { .. } => "roll",
    }
}

/// A step of a calculation in a few words: `stab 51 → 76 ×1.5`.
#[must_use]
pub fn step_in_words(step: &CalculationStep) -> String {
    let mut text = step.name.clone();
    if let Some(from) = &step.from {
        let _ = write!(text, " {from} →");
    }
    let _ = write!(text, " {}", step.to);
    if let Some(m) = step.modifier {
        let _ = write!(text, " ×{}", modifier(m));
    }
    if let Some(stage) = step.stage {
        let _ = write!(text, " stage {stage:+}");
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::tests::view;

    #[test]
    fn a_step_the_engine_finished_has_its_trace_and_others_have_none() {
        let view = view();
        // The engine plays the first two steps, and stops at the attack in the third.
        assert!(
            view.steps[0].engine_trace.is_empty(),
            "nothing runs before the battle"
        );
        let switch_in = &view.steps[1].engine_trace;
        assert!(
            switch_in.iter().any(|event| matches!(
                event,
                EngineEvent::Handler { effect, handler, .. }
                    if effect == "ability:intimidate" && handler == "onStart"
            )),
            "{switch_in:?}"
        );
        assert!(switch_in.iter().any(
            |event| matches!(event, EngineEvent::Change { text, .. } if text.contains("atk 0 → -1"))
        ));
        assert!(view.steps[2].engine_trace.is_empty());
        // Each is placed before the line of the log that follows it.
        let lines = view.steps[1].showdown_log();
        for (before, event) in view.steps[1].engine_trace_by_showdown_line() {
            assert_eq!(before, event.at());
            if let EngineEvent::Handler { effect, .. } = event
                && effect == "ability:intimidate"
            {
                assert!(lines[before].starts_with("|-ability|"), "{}", lines[before]);
            }
        }
    }

    #[test]
    fn the_first_damage_step_that_differs_is_found_by_name() {
        let step = |name: &str, from: Option<i64>, to: i64| CalculationStep {
            name: name.to_owned(),
            from: from.map(Into::into),
            to: to.into(),
            modifier: None,
            stage: None,
            effects: vec![],
        };
        let trace = |steps| DamageTrace {
            user: "p1a".to_owned(),
            move_id: "aerialace".to_owned(),
            target: "p2a".to_owned(),
            result: 0.into(),
            crit: false,
            steps,
            adds_up: true,
        };
        let showdown = trace(vec![
            step("base-damage", None, 36),
            step("add-2", Some(36), 38),
            step("random", Some(38), 34),
            step("final", Some(34), 34),
        ]);
        // A step only Showdown has, such as its trace's `crit-stage` here, isn't a difference.
        let same = trace(vec![
            step("base-damage", None, 36),
            step("add-2", Some(36), 38),
            step("random", Some(38), 34),
        ]);
        assert_eq!(first_difference(&same, &showdown), None);
        let differs = trace(vec![
            step("crit-stage", Some(1), 1),
            step("base-damage", None, 36),
            step("add-2", Some(36), 38),
            step("random", Some(38), 35),
            step("final", Some(35), 35),
        ]);
        let (place, theirs) = first_difference(&differs, &showdown).unwrap();
        assert_eq!(place, 3);
        assert_eq!(step_in_words(theirs), "random 38 → 34");
    }

    #[test]
    fn a_view_without_the_engines_trace_is_written_as_before() {
        let mut view = view();
        for step in &mut view.steps {
            step.engine_trace.clear();
        }
        let text = serde_json::to_string(&view).unwrap();
        assert!(!text.contains("engine_trace"));
    }

    #[test]
    fn the_engines_trace_is_placed_by_its_own_log_where_the_two_differ() {
        let mut step = view().steps[1].clone();
        let mut log: Vec<String> = step
            .showdown_log()
            .iter()
            .map(|l| (*l).to_owned())
            .collect();
        // The engine wrote a line Showdown didn't, before everything else.
        log.insert(0, "|-message|extra".to_owned());
        step.engine = EngineStep::Stopped { log: Some(log) };
        for event in &mut step.engine_trace {
            match event {
                EngineEvent::Handler { at, .. }
                | EngineEvent::Change { at, .. }
                | EngineEvent::Damage { at, .. }
                | EngineEvent::Roll { at, .. } => *at += 1,
            }
        }
        let placed = step.engine_trace_by_showdown_line();
        assert!(!placed.is_empty());
        for (before, event) in placed {
            assert_eq!(before + 1, event.at());
        }
    }
}
