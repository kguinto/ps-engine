//! A view for the terminal.
//!
//! Each row is one line, tagged with what kind of row it is. A damage calculation lists
//! its steps below it, and the roll where the engine first differs lists Showdown's stack
//! trace. The engine's own trace, tagged `engine`, comes after Showdown's rows that led to
//! a line, before the line, where the engine's log lines up with Showdown's. Requests and state are left out, since they're too big to read in a terminal;
//! the page has them.

use std::fmt::Write;

use super::{
    EngineStep, Row, Setup, View, draws, effect_did, engine_event, engine_event_kind, holder,
    modifier, roll_value, step_effect, step_in_words,
};
use crate::engine_events::EngineEvent;
use crate::trace::{AccuracyTrace, CalculationStep, DamageTrace, SpeedTrace, StackFrame};

/// What to show.
#[derive(Clone, Copy, Debug, Default)]
pub struct Options {
    /// Only this step, counted from 0.
    pub step: Option<usize>,
    /// Colour the tags, for a terminal.
    pub color: bool,
}

/// The view as text.
#[must_use]
pub fn text(view: &View, options: Options) -> String {
    let paint = Paint(options.color);
    let mut out = String::new();
    let patch = view.patch.as_deref().unwrap_or("newest");
    let commit: String = view.showdown.chars().take(7).collect();
    let _ = writeln!(out, "{}", paint.with("1", &view.name));
    let _ = writeln!(out, "{}", view.about);
    let _ = writeln!(
        out,
        "regulation {}, patch {patch}, Showdown {commit}",
        view.regulation
    );
    let _ = writeln!(out, "engine: {}", view.verdict.headline());
    if let Some(detail) = view.verdict.detail() {
        let _ = writeln!(out, "{detail}");
    }
    let _ = write!(out, "\n{}", setup_text(&view.setup, paint));
    for (index, step) in view.steps.iter().enumerate() {
        if options.step.is_some_and(|only| only != index) {
            continue;
        }
        let choices = step.heading(", ");
        let heading = format!("step {index}, turn {}: {choices}", step.turn);
        let _ = writeln!(out, "\n{}", paint.with("1", &heading));
        let engine = format!("      engine: {}", step.engine.describe(&view.verdict));
        let code = match step.engine {
            EngineStep::Stopped { .. } => "31",
            _ => "2",
        };
        let _ = writeln!(out, "{}", paint.with(code, &engine));
        let engine = step.engine_trace_by_showdown_line();
        let differences = step.damage_differences();
        let mut damage = 0;
        let mut engine_before = |out: &mut String, lines: usize| {
            for (_, event) in engine.iter().filter(|(before, _)| *before == lines) {
                let mut differs = None;
                if matches!(event, EngineEvent::Damage { .. }) {
                    differs = differences.get(damage).copied().flatten();
                    damage += 1;
                }
                let _ = writeln!(out, "{}", engine_text(event, differs, paint));
            }
        };
        for row in &step.rows {
            if let Row::Line { number, .. } = row {
                engine_before(&mut out, number - 1);
            }
            if let Some(line) = row_text(row, paint) {
                let _ = writeln!(out, "{line}");
            }
            if matches!(row, Row::Requests { .. }) {
                engine_before(&mut out, step.showdown_log().len());
            }
        }
        if step.quiet > 0 {
            let quiet = format!("      and {} effects that changed nothing", step.quiet);
            let _ = writeln!(out, "{}", paint.with("2", &quiet));
        }
    }
    out
}

/// The Pokémon as the battle begins: only where the two sides differ.
fn setup_text(setup: &Setup, paint: Paint) -> String {
    let heading = paint.with("1", "before the battle");
    if let Some(why) = &setup.engine_error {
        return format!("{heading}: {}\n", paint.with("31", why));
    }
    let differences: Vec<_> = setup.differences().collect();
    if differences.is_empty() {
        return format!(
            "{heading}: the engine has the same stats, HP, PP, items and abilities for all {} Pokémon\n",
            setup.pokemon.len()
        );
    }
    let count = match differences.len() {
        1 => "1 difference".to_owned(),
        n => format!("{n} differences"),
    };
    let mut out = format!("{heading}: {count}\n");
    for (pokemon, field) in differences {
        let line = format!(
            "      {}'s Pokémon {} ({}), {}: showdown {}, engine {}",
            pokemon.side,
            pokemon.place,
            pokemon.species,
            field.field,
            field.showdown,
            field.engine.as_deref().unwrap_or_default()
        );
        let _ = writeln!(out, "{}", paint.with("31", &line));
    }
    out
}

/// Colours text for a terminal, or leaves it alone.
#[derive(Clone, Copy)]
struct Paint(bool);

impl Paint {
    fn with(self, code: &str, text: &str) -> String {
        if self.0 {
            format!("\x1b[{code}m{text}\x1b[0m")
        } else {
            text.to_owned()
        }
    }
}

/// A row as text, or `None` for requests and state, which are left out.
fn row_text(row: &Row, paint: Paint) -> Option<String> {
    let tagged = |tag: &str, code: &str, text: &str| {
        format!("      {} {text}", paint.with(code, &format!("{tag:<7}")))
    };
    Some(match row {
        Row::Line { number, text } => format!("{number:>4}  {text}"),
        Row::Roll {
            number,
            possible,
            drawn,
            result,
            stack,
        } => {
            let mut text = tagged(
                "roll",
                "34",
                &format!("{number}: 1 of {possible} → {result}  ({drawn})"),
            );
            if let Some(stack) = stack {
                let _ = write!(text, "\n{}Showdown made it in:", " ".repeat(16));
                for frame in stack {
                    let _ = write!(text, "\n{}{}", " ".repeat(18), stack_frame(frame));
                }
            }
            text
        }
        Row::Draws { ties, targets } => tagged("draws", "2", &draws(*ties, *targets)),
        Row::Named { id, value } => tagged("tie", "35", &format!("{id} = {}", roll_value(value))),
        Row::Unnamed { event, order } => tagged(
            "tie?",
            "35",
            &format!("no name, in {event}: {}", order.join(", ")),
        ),
        Row::Effect { trace } => tagged(
            "effect",
            "36",
            &format!(
                "{} ({}) on {}: {}",
                trace.effect,
                holder(trace),
                trace.event,
                effect_did(trace)
            ),
        ),
        Row::Order { actions } => {
            let order: Vec<_> = actions
                .iter()
                .map(|a| {
                    format!(
                        "{} {} (priority {}, speed {})",
                        a.who, a.move_id, a.priority, a.speed
                    )
                })
                .collect();
            tagged("order", "36", &order.join(" → "))
        }
        Row::Damage { trace } => {
            tagged("damage", "33", &damage_summary(trace)) + &steps(&trace.steps)
        }
        Row::Speed { trace } => tagged("speed", "33", &speed_summary(trace)) + &steps(&trace.steps),
        Row::Accuracy { trace } => {
            tagged("accuracy", "33", &accuracy_summary(trace)) + &steps(&trace.steps)
        }
        Row::Requests { .. } | Row::State { .. } => return None,
    })
}

/// An event of the engine's trace as a line. A damage calculation lists its steps, and
/// says which first differs from Showdown's, if one does.
fn engine_text(
    event: &EngineEvent,
    differs: Option<(usize, &CalculationStep)>,
    paint: Paint,
) -> String {
    let mut text = format!(
        "      {} {}: {}",
        paint.with("32", &format!("{:<7}", "engine")),
        engine_event_kind(event),
        engine_event(event)
    );
    if let EngineEvent::Damage { trace, .. } = event {
        text += &steps(&trace.steps);
        if let Some((place, showdown)) = differs {
            let line = format!(
                "first differs from Showdown at {}: engine {}, Showdown {}",
                trace.steps[place].name,
                step_in_words(&trace.steps[place]),
                step_in_words(showdown)
            );
            let _ = write!(text, "\n{}{}", " ".repeat(16), paint.with("31", &line));
        }
    }
    text
}

/// A frame of Showdown's stack trace, as V8 writes one, without the column.
#[must_use]
pub fn stack_frame(frame: &StackFrame) -> String {
    format!("at {} ({}:{})", frame.call, frame.file, frame.line)
}

/// A calculation's steps, a line each. One step alone says no more than the result.
fn steps(steps: &[CalculationStep]) -> String {
    let mut text = String::new();
    for step in steps.iter().filter(|_| steps.len() > 1) {
        let _ = write!(text, "\n{}{}", " ".repeat(16), calculation_step(step));
    }
    text
}

/// A damage calculation in one line.
#[must_use]
pub fn damage_summary(trace: &DamageTrace) -> String {
    let mut text = format!(
        "{} {} → {}: {}",
        trace.user, trace.move_id, trace.target, trace.result
    );
    if trace.crit {
        text.push_str(", a critical hit");
    }
    text + adds_up(trace.adds_up)
}

/// How a speed was worked out, in one line.
#[must_use]
pub fn speed_summary(trace: &SpeedTrace) -> String {
    format!("{}: {}{}", trace.who, trace.result, adds_up(trace.adds_up))
}

/// How an accuracy was worked out, in one line.
#[must_use]
pub fn accuracy_summary(trace: &AccuracyTrace) -> String {
    let result = if trace.result == true {
        "can't miss".to_owned()
    } else {
        format!("{}%", trace.result)
    };
    format!(
        "{} {} → {}: {result}{}",
        trace.user,
        trace.move_id,
        trace.target,
        adds_up(trace.adds_up)
    )
}

fn adds_up(adds_up: bool) -> &'static str {
    if adds_up {
        ""
    } else {
        " (its steps don't add up)"
    }
}

/// One step of a calculation in one line.
#[must_use]
pub fn calculation_step(step: &CalculationStep) -> String {
    let mut text = format!("{:<14}", step.name);
    if let Some(from) = &step.from {
        let _ = write!(text, "{from} → ");
    }
    let _ = write!(text, "{}", step.to);
    if let Some(m) = step.modifier {
        let _ = write!(text, "  ×{}", modifier(m));
    }
    if let Some(stage) = step.stage {
        let _ = write!(text, "  stage {stage:+}");
    }
    for effect in &step.effects {
        let _ = write!(text, "  [{}]", step_effect(effect));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::tests::{view, view_differing_at_accuracy, view_with_a_different_speed};

    fn shown(step: Option<usize>) -> String {
        let view = view();
        text(&view, Options { step, color: false })
    }

    #[test]
    fn it_has_the_verdict_lines_rolls_and_damage() {
        let text = shown(None);
        assert!(text.contains("engine: unported: move: Raging Fury"));
        assert!(text.contains("|move|"));
        assert!(text.contains("roll    1: 1 of "));
        assert!(text.contains("damage  "));
        assert!(text.contains("random"));
        assert!(text.contains("speed   p1a: "), "{text}");
        assert!(
            text.contains("accuracy p1a ") && text.contains("%\n"),
            "{text}"
        );
        assert!(!text.contains('\x1b'));
    }

    #[test]
    fn the_roll_that_differs_lists_showdowns_stack_trace() {
        let text = text(&view_differing_at_accuracy(), Options::default());
        let (_, after) = text
            .split_once("Showdown made it in:\n")
            .unwrap_or_else(|| panic!("{text}"));
        let frames: Vec<_> = after.lines().take(3).map(str::trim).collect();
        assert!(
            frames[0].starts_with("at PRNG.randomChance (sim/prng.ts:"),
            "{text}"
        );
        assert!(frames[2].starts_with("at BattleActions.hitStepAccuracy (sim/battle-actions.ts:"));
        assert_eq!(text.matches("Showdown made it in").count(), 1);
    }

    #[test]
    fn a_step_stopped_partway_shows_the_engines_trace_where_it_stopped() {
        let mut view = view();
        view.steps[1] = crate::view::engine_side::tests::stopped_at_intimidate();
        let stopped = view.steps[1].engine_log().unwrap().len();
        let text = text(
            &view,
            Options {
                step: Some(1),
                color: false,
            },
        );
        assert!(
            text.contains("engine: stopped partway, with its log and trace up to there: "),
            "{text}"
        );
        // Intimidate's handler comes right after the engine's last line, before Showdown's
        // next.
        let (before, after) = text
            .split_once("engine  handler: ability:intimidate")
            .unwrap_or_else(|| panic!("{text}"));
        let last_line = before
            .lines()
            .rev()
            .find_map(|line| line.trim_start().split_once("  |"))
            .map(|(number, _)| number.trim().parse::<usize>().unwrap());
        assert_eq!(last_line, Some(stopped), "{text}");
        assert!(after.contains(&format!("{:>4}  |", stopped + 1)), "{text}");
    }

    #[test]
    fn the_engines_trace_comes_before_the_line_that_follows_it() {
        let text = shown(Some(1));
        let (before, _) = text
            .split_once("|-ability|")
            .unwrap_or_else(|| panic!("{text}"));
        // The line before the one with its number.
        let last = before.lines().rev().nth(1).unwrap_or_default();
        assert!(
            last.trim_start()
                .starts_with("engine  handler: ability:intimidate (p1b) onStart"),
            "{text}"
        );
        assert!(text.contains("engine  change: "), "{text}");
    }

    #[test]
    fn the_setup_is_summed_up_when_it_matches() {
        let text = shown(None);
        assert!(
            text.contains("before the battle: the engine has the same stats"),
            "{text}"
        );
    }

    #[test]
    fn a_setup_difference_is_listed() {
        let shown = text(&view_with_a_different_speed(), Options::default());
        assert!(
            shown.contains("before the battle: 1 difference\n"),
            "{shown}"
        );
        assert!(shown.contains("p2's Pokémon 1 ("), "{shown}");
        assert!(shown.contains("), spe: showdown "), "{shown}");
    }

    #[test]
    fn one_step_can_be_shown_alone() {
        let text = shown(Some(0));
        assert!(text.contains("step 0, turn 0: the battle starts"));
        assert!(text.contains("engine: the same as Showdown"));
        assert!(!text.contains("step 1,"));
    }

    #[test]
    fn a_calculation_has_its_steps_unless_there_is_only_one() {
        let step = |name: &str, from: Option<i64>, to: i64| CalculationStep {
            name: name.to_owned(),
            from: from.map(Into::into),
            to: to.into(),
            modifier: None,
            stage: None,
            effects: vec![],
        };
        let trace = SpeedTrace {
            who: "p1a".to_owned(),
            result: -50,
            steps: vec![step("stat", None, 50), step("trick-room", Some(50), -50)],
            adds_up: false,
        };
        assert_eq!(speed_summary(&trace), "p1a: -50 (its steps don't add up)");
        assert!(steps(&trace.steps).contains("trick-room    50 → -50"));
        assert_eq!(steps(&trace.steps[..1]), "");
    }
}
