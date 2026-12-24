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
use crate::engine_events::{EngineEvent, OrderEntry, RollFrom};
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
    /// where it goes beside Showdown's log, by how the two logs line up. In a step the
    /// engine stopped partway through, what it did after its last line goes right after
    /// that line, where it stopped. Without the engine's log, it all goes at the end.
    #[must_use]
    pub fn engine_trace_by_showdown_line(&self) -> Vec<(usize, &EngineEvent)> {
        let showdown = self.showdown_log();
        let Some(engine) = self.engine_log() else {
            return self
                .engine_trace
                .iter()
                .map(|event| (showdown.len(), event))
                .collect();
        };
        let pairs = log_diff::pair_up(&showdown, &engine);
        let showdown_before = |place: usize| {
            pairs[..place]
                .iter()
                .filter(|pair| pair.showdown.is_some())
                .count()
        };
        let partway = matches!(self.engine, EngineStep::Stopped { partway: true, .. });
        let before = |at: usize| {
            if partway && at == engine.len() {
                return engine.len().checked_sub(1).map_or(0, |last| {
                    pairs
                        .iter()
                        .position(|pair| pair.engine == Some(last))
                        .map_or(showdown.len(), |place| showdown_before(place + 1))
                });
            }
            pairs
                .iter()
                .position(|pair| pair.engine == Some(at))
                .map_or(showdown.len(), showdown_before)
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
            moment,
            ..
        } => {
            let mut text = format!(
                "{effect} ({}) {handler}",
                holder.as_deref().unwrap_or("field")
            );
            if !moment.is_empty() {
                let _ = write!(text, " at {moment}");
            }
            text
        }
        EngineEvent::Order { name, entries, .. } => {
            let entries: Vec<_> = entries.iter().map(order_entry).collect();
            format!("{name}: {}", entries.join(" → "))
        }
        EngineEvent::Tie {
            name, tied, rolled, ..
        } => {
            let groups: Vec<_> = tied.iter().map(|group| group.join(", ")).collect();
            let rolled = if *rolled {
                ""
            } else {
                " (not rolled: the order couldn't change anything)"
            };
            format!("{name}: {}{rolled}", groups.join("; "))
        }
        EngineEvent::Change { text, .. } => text.clone(),
        EngineEvent::Unsupported { text, .. } => format!("{text} (stops at the next check)"),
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

/// One thing in an order, as Showdown's order shows a move: `p2b nastyplot (priority 0,
/// speed 50)`, with a fraction of priority written into the priority, as Showdown adds
/// it, and a sub-order if there is one.
fn order_entry(entry: &OrderEntry) -> String {
    let mut text = entry.who.clone();
    if let Some(what) = &entry.what {
        let _ = write!(text, " {what}");
    }
    let mut parts = Vec::new();
    if let Some(priority) = entry.priority {
        parts.push(format!(
            "priority {}",
            tenths(i32::from(priority) * 10 + i32::from(entry.fraction.unwrap_or(0)))
        ));
    }
    if let Some(speed) = entry.speed {
        parts.push(format!("speed {speed}"));
    }
    if let Some(sub_order) = entry.sub_order {
        parts.push(format!("sub-order {sub_order}"));
    }
    if !parts.is_empty() {
        let _ = write!(text, " ({})", parts.join(", "));
    }
    text
}

/// A number of tenths as a decimal, as JavaScript writes it: `1`, `0.1`, `-0.1`.
fn tenths(tenths: i32) -> String {
    let sign = if tenths < 0 { "-" } else { "" };
    let (whole, tenth) = (tenths.abs() / 10, tenths.abs() % 10);
    if tenth == 0 {
        format!("{sign}{whole}")
    } else {
        format!("{sign}{whole}.{tenth}")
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

/// What kind of event of the engine's trace it is, as a tag: `handler`, `change`,
/// `damage`, `roll`, `order`, `tie` or `unsupported`.
#[must_use]
pub const fn engine_event_kind(event: &EngineEvent) -> &'static str {
    match event {
        EngineEvent::Handler { .. } => "handler",
        EngineEvent::Change { .. } => "change",
        EngineEvent::Damage { .. } => "damage",
        EngineEvent::Roll { .. } => "roll",
        EngineEvent::Order { .. } => "order",
        EngineEvent::Tie { .. } => "tie",
        EngineEvent::Unsupported { .. } => "unsupported",
    }
}

/// The kind of Showdown's rows an event of the engine's trace goes with, if a page hides
/// them together: an order with Showdown's move order, and a tie with its ties and
/// targets.
#[must_use]
pub const fn engine_event_filter(event: &EngineEvent) -> Option<&'static str> {
    match event {
        EngineEvent::Order { .. } => Some("order"),
        EngineEvent::Tie { .. } => Some("named"),
        _ => None,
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
pub(crate) mod tests {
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
    fn orders_ties_and_moments_are_written_as_showdowns_are() {
        let name = "t1:start:move-order".parse().unwrap();
        let entry = |who: &str, priority: i8, fraction: i8| OrderEntry {
            who: who.to_owned(),
            what: Some("nastyplot".to_owned()),
            priority: Some(priority),
            fraction: Some(fraction),
            speed: Some(50),
            sub_order: None,
        };
        let order = EngineEvent::Order {
            at: 0,
            name,
            entries: vec![entry("p2b", 0, 1), entry("p2a", 0, 0), entry("p1a", 1, -1)],
        };
        assert_eq!(
            engine_event(&order),
            "t1:start:move-order: p2b nastyplot (priority 0.1, speed 50) → \
             p2a nastyplot (priority 0, speed 50) → p1a nastyplot (priority 0.9, speed 50)"
        );
        let switches = EngineEvent::Order {
            at: 0,
            name: "t1:start:switch-order".parse().unwrap(),
            entries: vec![OrderEntry {
                who: "p1a".to_owned(),
                what: None,
                priority: None,
                fraction: None,
                speed: Some(-50),
                sub_order: None,
            }],
        };
        assert_eq!(
            engine_event(&switches),
            "t1:start:switch-order: p1a (speed -50)"
        );
        assert_eq!(tenths(-1), "-0.1");
        assert_eq!(tenths(-11), "-1.1");
        assert_eq!(tenths(20), "2");

        let tie = |rolled| EngineEvent::Tie {
            at: 0,
            name: "t1:end:effect-order".parse().unwrap(),
            tied: vec![
                vec!["p1a".to_owned(), "p2a".to_owned()],
                vec!["p1b".to_owned(), "p2b".to_owned()],
            ],
            rolled,
        };
        assert_eq!(
            engine_event(&tie(true)),
            "t1:end:effect-order: p1a, p2a; p1b, p2b"
        );
        assert_eq!(
            engine_event(&tie(false)),
            "t1:end:effect-order: p1a, p2a; p1b, p2b \
             (not rolled: the order couldn't change anything)"
        );
        assert_eq!(engine_event_filter(&tie(false)), Some("named"));
        assert_eq!(engine_event_filter(&order), Some("order"));

        let handler = |moment: &str| EngineEvent::Handler {
            at: 0,
            effect: "ability:speedboost".to_owned(),
            holder: Some("p1a".to_owned()),
            handler: "onResidual".to_owned(),
            moment: moment.to_owned(),
        };
        assert_eq!(
            engine_event(&handler("end-28")),
            "ability:speedboost (p1a) onResidual at end-28"
        );
        // A view made before handlers had a moment reads as before.
        assert_eq!(
            engine_event(&handler("")),
            "ability:speedboost (p1a) onResidual"
        );
        assert_eq!(engine_event_filter(&handler("")), None);
    }

    #[test]
    fn the_engines_handlers_say_their_moment() {
        let view = view();
        let moments: Vec<_> = view.steps[1]
            .engine_trace
            .iter()
            .filter_map(|event| match event {
                EngineEvent::Handler { moment, .. } => Some(moment.as_str()),
                _ => None,
            })
            .collect();
        assert!(!moments.is_empty());
        assert!(
            moments.iter().all(|moment| *moment == "switch-in"),
            "{moments:?}"
        );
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
        step.engine = EngineStep::Stopped {
            log: Some(log),
            partway: false,
        };
        for event in &mut step.engine_trace {
            match event {
                EngineEvent::Handler { at, .. }
                | EngineEvent::Change { at, .. }
                | EngineEvent::Damage { at, .. }
                | EngineEvent::Roll { at, .. }
                | EngineEvent::Order { at, .. }
                | EngineEvent::Tie { at, .. }
                | EngineEvent::Unsupported { at, .. } => *at += 1,
            }
        }
        let placed = step.engine_trace_by_showdown_line();
        assert!(!placed.is_empty());
        for (before, event) in placed {
            assert_eq!(before + 1, event.at());
        }
    }

    /// The example's second step as if the engine had stopped partway, just before
    /// Intimidate's handler ran, with its log and trace up to there.
    pub(crate) fn stopped_at_intimidate() -> StepView {
        let mut step = view().steps[1].clone();
        let at = step
            .engine_trace
            .iter()
            .find(|event| matches!(event, EngineEvent::Handler { effect, .. } if effect == "ability:intimidate"))
            .map(EngineEvent::at)
            .unwrap();
        assert!(at > 0 && at < step.showdown_log().len());
        let log = step.showdown_log()[..at]
            .iter()
            .map(|line| (*line).to_owned())
            .collect();
        step.engine = EngineStep::Stopped {
            log: Some(log),
            partway: true,
        };
        step.engine_trace.retain(|event| event.at() <= at);
        step
    }

    #[test]
    fn a_step_stopped_partway_has_its_trace_up_to_where_it_stopped() {
        let mut step = stopped_at_intimidate();
        let stopped = step.engine_log().unwrap().len();
        let placed = step.engine_trace_by_showdown_line();
        assert!(placed.iter().any(|(_, event)| event.at() == stopped));
        // What it did after its last line goes right after that line, not at the end.
        for (before, event) in placed {
            assert_eq!(before, event.at());
        }
        let EngineStep::Stopped { partway, .. } = &mut step.engine else {
            unreachable!();
        };
        *partway = false;
        let showdown = step.showdown_log().len();
        let at_the_end = step.engine_trace_by_showdown_line();
        assert!(
            at_the_end
                .iter()
                .any(|(before, event)| event.at() == stopped && *before == showdown)
        );
    }

    #[test]
    fn without_the_engines_log_its_trace_goes_at_the_end() {
        let mut step = stopped_at_intimidate();
        step.engine = EngineStep::Stopped {
            log: None,
            partway: true,
        };
        let showdown = step.showdown_log().len();
        let placed = step.engine_trace_by_showdown_line();
        assert!(!placed.is_empty());
        assert!(placed.iter().all(|(before, _)| *before == showdown));
    }
}
