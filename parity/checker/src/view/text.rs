//! A view for the terminal.
//!
//! Each row is one line. Showdown's own log lines are shown as they are, after their
//! number. Everything else is `[kind|field|field…]`: `[showdown roll|…]` for a row of
//! Showdown's trace, and `[roll|…]`, `[handler|…]`, `[change:log|…]` and so on for the
//! engine's (`wording.rs` has the format). A damage calculation lists its steps below it,
//! and the roll where the engine first differs lists Showdown's stack trace. The engine's
//! own trace comes after Showdown's rows that led to a line, before the line, where the
//! engine's log lines up with Showdown's. Its changes are shown up to a level
//! ([`Options::changes`]): those in the log, those the player sees too, or all, including
//! the notes Showdown keeps for itself. Requests and state are left out, since they're
//! too big to read in a terminal; the page has them.

use std::fmt::Write;

use super::{EngineStep, Row, Setup, View};
use crate::engine_events::{ChangeLevel, EngineEvent};
use crate::trace::CalculationStep;
use crate::wording::{
    accuracy_head, accuracy_outcome, calculation_step, damage_head, damage_outcome, draws,
    effect_did, engine_line, holder, roll_value, showdown_line, speed_outcome, stack_frame,
    step_in_words,
};

/// What to show.
#[derive(Clone, Copy, Debug, Default)]
pub struct Options {
    /// Only this step, counted from 0.
    pub step: Option<usize>,
    /// Color the tags, for a terminal.
    pub color: bool,
    /// The most hidden of the engine's changes to show: [`ChangeLevel::Log`] for those in the
    /// log, [`ChangeLevel::Player`] (the default) for those its player sees too, and
    /// [`ChangeLevel::Internal`] for all.
    pub changes: ChangeLevel,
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
        let engine = step.engine_trace_by_showdown_line(options.changes);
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

/// Colors text for a terminal, or leaves it alone.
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
    let tagged = |kind: &str, code: &str, fields: &[&str]| {
        format!("      {}", paint.with(code, &showdown_line(kind, fields)))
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
                &[
                    &number.to_string(),
                    &format!("1 of {possible} → {result}"),
                    &format!("drawn {drawn}"),
                ],
            );
            if let Some(stack) = stack {
                let _ = write!(text, "\n{}Showdown made it in:", " ".repeat(16));
                for frame in stack {
                    let _ = write!(text, "\n{}{}", " ".repeat(18), stack_frame(frame));
                }
            }
            text
        }
        Row::Draws { ties, targets } => tagged("draws", "2", &[&draws(*ties, *targets)]),
        Row::Named { id, value } => tagged("tie", "35", &[&id.to_string(), &roll_value(value)]),
        Row::Unnamed { event, order } => tagged("unnamed tie", "35", &[event, &order.join(", ")]),
        Row::Effect { trace } => tagged(
            "effect",
            "36",
            &[
                &trace.effect,
                holder(trace),
                &trace.event,
                &effect_did(trace),
            ],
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
            tagged("order", "36", &[&order.join(" → ")])
        }
        Row::Damage { trace } => {
            tagged(
                "damage",
                "33",
                &[&damage_head(trace), &damage_outcome(trace)],
            ) + &steps(&trace.steps)
        }
        Row::Speed { trace } => {
            tagged("speed", "33", &[&trace.who, &speed_outcome(trace)]) + &steps(&trace.steps)
        }
        Row::Accuracy { trace } => {
            tagged(
                "accuracy",
                "33",
                &[&accuracy_head(trace), &accuracy_outcome(trace)],
            ) + &steps(&trace.steps)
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
    let mut text = format!("      {}", paint.with("32", &engine_line(event)));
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

/// A calculation's steps, a line each. One step alone says no more than the result.
fn steps(steps: &[CalculationStep]) -> String {
    let mut text = String::new();
    for step in steps.iter().filter(|_| steps.len() > 1) {
        let _ = write!(text, "\n{}{}", " ".repeat(16), calculation_step(step));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trace::SpeedTrace;
    use crate::view::tests::{view, view_differing_at_accuracy, view_with_a_different_speed};
    use crate::wording::speed_summary;

    fn shown(step: Option<usize>) -> String {
        let view = view();
        text(
            &view,
            Options {
                step,
                ..Options::default()
            },
        )
    }

    #[test]
    fn it_has_the_verdict_lines_rolls_and_damage() {
        let text = shown(None);
        assert!(text.contains("engine: unported: move: Burning Jealousy"));
        assert!(text.contains("|move|"));
        assert!(text.contains("[showdown roll|1|1 of "), "{text}");
        assert!(text.contains("[showdown damage|"));
        assert!(text.contains("random"));
        assert!(text.contains("[showdown speed|p1a|"), "{text}");
        assert!(
            text.contains("[showdown accuracy|p1a ") && text.contains("%]\n"),
            "{text}"
        );
        assert!(!text.contains('\x1b'));
    }

    #[test]
    fn changes_are_shown_up_to_the_level_asked_for() {
        let mut view = view();
        for level in [ChangeLevel::Log, ChangeLevel::Player, ChangeLevel::Internal] {
            view.steps[1].engine_trace.push(EngineEvent::Change {
                at: 0,
                level,
                who: "p1a".to_owned(),
                text: "something".to_owned(),
            });
        }
        let at = |changes| {
            text(
                &view,
                Options {
                    changes,
                    ..Options::default()
                },
            )
        };
        let (log, player, all) = (
            at(ChangeLevel::Log),
            at(ChangeLevel::Player),
            at(ChangeLevel::Internal),
        );
        assert!(log.contains("[change:log|"), "{log}");
        assert!(!log.contains("[change:player|") && !log.contains("[change:internal|"));
        assert!(player.contains("[change:player|"), "{player}");
        assert!(!player.contains("[change:internal|"));
        assert!(all.contains("[change:internal|"), "{all}");
        assert_eq!(text(&view, Options::default()), player);
    }

    #[test]
    fn the_levels_are_picked_by_name() {
        assert_eq!(ChangeLevel::from_option("log"), Some(ChangeLevel::Log));
        assert_eq!(ChangeLevel::from_option("all"), Some(ChangeLevel::Internal));
        assert_eq!(ChangeLevel::from_option("internal"), None);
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
                ..Options::default()
            },
        );
        assert!(
            text.contains("engine: stopped partway, with its log and trace up to there: "),
            "{text}"
        );
        // Intimidate's handler comes right after the engine's last line, before Showdown's
        // next.
        let (before, after) = text
            .split_once("[handler|ability:intimidate|")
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
                .starts_with("[handler|ability:intimidate|p1b|onStart"),
            "{text}"
        );
        assert!(text.contains("[change:log|"), "{text}");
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
