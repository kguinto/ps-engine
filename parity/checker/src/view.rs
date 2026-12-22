//! The parity viewer: one battle laid out step by step, for finding out why the
//! engine and Showdown part ways.
//!
//! [`build`] puts a recording and its trace together into a [`View`]: for each step,
//! the log lines in order, with everything that happened between them placed just
//! above the line that followed it. That's rolls, ties and targets, effects that did
//! something, the order moves were put in, and damage, speed and accuracy step by step. The
//! requests and state come at the end. A view is data, so it can be saved and drawn
//! later: [`html`] makes a page and [`text`] a terminal view. [`summary`] says it in
//! words.
//!
//! The roll where the engine first differs from Showdown, if it does at a roll Showdown made,
//! has Showdown's stack trace with it, so that it says which of Showdown's code made the roll.
//! The trace has one for every roll, but only that one is kept, so that a view stays small and
//! the same as before for every other battle.
//!
//! Before the steps, a view shows each Pokémon as the battle begins, Showdown's and
//! the engine's side by side: the stats, HP, PP, item and ability the engine works out
//! when it sets a battle up. That's [`Setup`], made in `view/setup.rs`.
//!
//! Each step says what the engine did with it ([`EngineStep`]): played it the same, stopped
//! there or first differed there, perhaps with its own log, or never got there. A page shows
//! that log beside Showdown's, with what differs marked. Until the engine can finish a step,
//! there's none to show.
//!
//! A step the engine finished also has the engine's own trace ([`EngineEvent`]): which of
//! its effects' handlers ran, what changed, and its rolls, each placed before the line of
//! its log that followed. Pages and the terminal show it beside Showdown's trace. A view
//! without one, such as one where the engine stopped at the first step, is written as
//! before it had them.

pub mod html;
mod log_diff;
mod row_html;
mod setup;
mod step_html;
pub mod summary;
pub mod text;

pub use setup::{PokemonSetup, Setup, SetupField};

use ps_engine::{Pick, RollId, RollValue};
use serde::{Deserialize, Serialize};

use crate::check::Outcome;
use crate::engine_trace::{EngineEvent, RollFrom};
use crate::recording::{Choices, Recording, Requests, Roll, Scenario, Snapshot};
use crate::trace::{
    AccuracyTrace, ActionTrace, CalculationStep, DamageTrace, EffectTrace, Event, Source,
    SpeedTrace, StackFrame, Trace,
};
use crate::verdict::{Difference, Mismatch, Part, Place, Value, Verdict};

/// One battle, laid out step by step.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct View {
    /// The scenario's name, such as `attack/life-orb`, or `random/0279`.
    pub name: String,
    /// What the scenario is for.
    pub about: String,
    /// The regulation.
    pub regulation: String,
    /// The game patch, or `None` for the newest.
    pub patch: Option<String>,
    /// The Showdown commit it was recorded on.
    pub showdown: String,
    /// The checker's verdict.
    pub verdict: Verdict,
    /// Each Pokémon as the battle begins, on both sides.
    pub setup: Setup,
    /// Each step.
    pub steps: Vec<StepView>,
}

/// One step: what was chosen, then everything that followed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StepView {
    /// The turn it starts in. Leads come in on turn 0. A turn can take several steps,
    /// when someone has to choose a Pokémon partway through, but a step never holds
    /// more than one turn.
    pub turn: u32,
    /// What the players chose. The first step has no choices: it starts the battle.
    pub choices: Choices,
    /// What the engine did with the step.
    pub engine: EngineStep,
    /// What happened, in order.
    pub rows: Vec<Row>,
    /// How many times an effect ran and changed nothing. They aren't shown.
    pub quiet: usize,
    /// The engine's trace of the step, if it finished it. Each event is placed by the lines
    /// of the engine's own log before it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub engine_trace: Vec<EngineEvent>,
}

/// What the engine did with a step.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum EngineStep {
    /// It played the step the same as Showdown, so its log is the same too.
    Played,
    /// It stopped here, or first differed here. The view's verdict says why.
    Stopped {
        /// The engine's log of the step, if it finished it. Otherwise nothing is known.
        log: Option<Vec<String>>,
    },
    /// It stopped before this step.
    NotReached,
}

/// One row of a step.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Row {
    /// A line of the log.
    Line {
        /// Its number in the step, from 1, as the checker counts them.
        number: usize,
        /// The line.
        text: String,
    },
    /// A roll the engine makes too.
    Roll {
        /// Its number in the step, from 1, as the checker counts them.
        number: usize,
        /// How many results were possible.
        possible: u32,
        /// The number drawn.
        drawn: u32,
        /// The result.
        result: u32,
        /// Showdown's stack trace when it made the roll, innermost frame first, if this is
        /// where the engine first differs.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stack: Option<Vec<StackFrame>>,
    },
    /// Numbers Showdown drew for ties and targets. The engine is given those by name
    /// instead, so it draws none.
    Draws {
        /// How many, for ties.
        ties: usize,
        /// How many, for targets.
        targets: usize,
    },
    /// A tie's order or a random target, under the name the engine is given it by.
    Named {
        /// Its name.
        id: RollId,
        /// The order, or the target.
        value: RollValue,
    },
    /// A tie that has no name.
    Unnamed {
        /// Showdown's event.
        event: String,
        /// What was tied, in Showdown's order.
        order: Vec<String>,
    },
    /// An effect that did something.
    Effect {
        /// The effect, and what it did.
        trace: EffectTrace,
    },
    /// The order Showdown put moves in.
    Order {
        /// The moves, first to last.
        actions: Vec<ActionTrace>,
    },
    /// A damage calculation, where it ended.
    Damage {
        /// The calculation.
        trace: DamageTrace,
    },
    /// How a Pokémon's speed was worked out, when it changed.
    Speed {
        /// The calculation.
        trace: SpeedTrace,
    },
    /// How a move's accuracy was worked out, before the roll for it.
    Accuracy {
        /// The calculation.
        trace: AccuracyTrace,
    },
    /// What each side was asked next.
    Requests {
        /// The requests.
        requests: Requests,
    },
    /// The state at the end of the step.
    State {
        /// The state.
        state: Snapshot,
    },
}

/// Where a scenario came from, for the top of the view.
pub struct About<'a> {
    /// Its name.
    pub name: &'a str,
    /// How the checker found it.
    pub outcome: &'a Outcome,
    /// The engine's trace of each step it finished, from [`check::check_traced`](crate::check::check_traced).
    pub engine: &'a [Vec<EngineEvent>],
}

/// What the engine did with each step, from where the checker's verdict is. If it
/// went wrong before the battle, it reached no step, and the reason is at the top.
fn engine_steps(outcome: &Outcome, count: usize) -> Vec<EngineStep> {
    (0..count)
        .map(|index| {
            if index < outcome.steps {
                EngineStep::Played
            } else if outcome.step == Some(index) {
                EngineStep::Stopped {
                    log: outcome.engine_log.clone(),
                }
            } else {
                EngineStep::NotReached
            }
        })
        .collect()
}

/// Lays out a recording and its trace.
///
/// # Errors
///
/// If the trace isn't of this recording: a different number of steps, rolls that
/// don't match, or events out of order.
pub fn build(
    about: &About<'_>,
    scenario: &Scenario,
    recording: &Recording,
    trace: &Trace,
) -> Result<View, String> {
    if trace.showdown != recording.showdown {
        return Err(format!(
            "the trace is from Showdown {}, the recording from {}",
            trace.showdown, recording.showdown
        ));
    }
    if trace.steps.len() != recording.steps.len() {
        return Err(format!(
            "the trace has {} steps, the recording {}",
            trace.steps.len(),
            recording.steps.len()
        ));
    }
    let engine = engine_steps(about.outcome, recording.steps.len());
    let differing = differing_roll(&about.outcome.verdict);
    let steps = recording
        .steps
        .iter()
        .zip(&trace.steps)
        .zip(engine)
        .enumerate()
        .map(|(index, ((step, traced), engine))| {
            let stack_of = |roll: usize| {
                (differing == Some((index, roll)))
                    .then(|| trace.stacks.get(roll_stack(&traced.events, roll)?).cloned())
                    .flatten()
            };
            let rows = rows(&step.log, &step.rolls, &traced.events, stack_of)
                .map_err(|why| format!("step {index}: {why}"))?;
            let mut rows = rows;
            rows.push(Row::Requests {
                requests: step.requests.clone(),
            });
            rows.push(Row::State {
                state: step.state.clone(),
            });
            let turn = index
                .checked_sub(1)
                .map_or(0, |before| recording.steps[before].state.turn);
            Ok(StepView {
                turn,
                choices: step.choices.clone(),
                engine,
                rows,
                quiet: traced.quiet,
                engine_trace: about.engine.get(index).cloned().unwrap_or_default(),
            })
        })
        .collect::<Result<_, String>>()?;
    let setup = setup::setup(scenario, &recording.setup);
    Ok(View {
        name: about.name.to_owned(),
        about: scenario.about.clone(),
        regulation: scenario.regulation.to_string(),
        patch: scenario.patch.map(|patch| patch.to_string()),
        showdown: recording.showdown.clone(),
        verdict: about.outcome.verdict.clone(),
        setup,
        steps,
    })
}

/// The step and roll, from 0, where the engine first differs from Showdown, if it's a roll
/// Showdown made.
fn differing_roll(verdict: &Verdict) -> Option<(usize, usize)> {
    match verdict {
        Verdict::Mismatch(Mismatch::Difference(Difference {
            place:
                Place::Step {
                    index,
                    part: Part::Roll(number),
                },
            showdown: Value::Roll(_),
            ..
        })) => Some((*index, number.checked_sub(1)?)),
        _ => None,
    }
}

/// Where a roll's stack trace is in the trace's `stacks`.
fn roll_stack(events: &[Event], roll: usize) -> Option<usize> {
    events.iter().find_map(|event| match event {
        Event::Draw {
            source: Source::Roll,
            roll: Some(number),
            stack,
            ..
        } if *number == roll => *stack,
        _ => None,
    })
}

/// A step's log, with its events placed above the lines that followed them. `stack_of` gives
/// the stack trace to keep for a roll, by its place in the step's rolls, from 0.
fn rows(
    log: &[String],
    rolls: &[Roll],
    events: &[Event],
    stack_of: impl Fn(usize) -> Option<Vec<StackFrame>>,
) -> Result<Vec<Row>, String> {
    if events.windows(2).any(|pair| pair[0].at() > pair[1].at()) {
        return Err("the trace's events are out of order".to_owned());
    }
    if let Some(event) = events.iter().find(|event| event.at() > log.len()) {
        return Err(format!(
            "an event is placed after line {}, past the end of the log",
            event.at()
        ));
    }
    let mut rows = Vec::new();
    let mut events = events.iter().peekable();
    for at in 0..=log.len() {
        while let Some(event) = events.next_if(|event| event.at() == at) {
            add(&mut rows, row(event, rolls, &stack_of)?);
        }
        if let Some(text) = log.get(at) {
            rows.push(Row::Line {
                number: at + 1,
                text: text.clone(),
            });
        }
    }
    let used = rows
        .iter()
        .filter(|row| matches!(row, Row::Roll { .. }))
        .count();
    if used != rolls.len() {
        return Err(format!(
            "the trace has {used} rolls, the recording {}",
            rolls.len()
        ));
    }
    Ok(rows)
}

/// Adds a row, putting draws for ties and targets together with any just before.
fn add(rows: &mut Vec<Row>, row: Row) {
    if let (
        Some(Row::Draws { ties, targets }),
        Row::Draws {
            ties: more_ties,
            targets: more_targets,
        },
    ) = (rows.last_mut(), &row)
    {
        *ties += more_ties;
        *targets += more_targets;
    } else {
        rows.push(row);
    }
}

fn row(
    event: &Event,
    rolls: &[Roll],
    stack_of: impl Fn(usize) -> Option<Vec<StackFrame>>,
) -> Result<Row, String> {
    Ok(match event {
        Event::Draw {
            source: Source::Roll,
            roll,
            possible,
            result,
            ..
        } => {
            let index = roll.ok_or("a roll without its number")?;
            let Some(&Roll(recorded, drawn)) = rolls.get(index) else {
                return Err(format!("roll {} isn't in the recording", index + 1));
            };
            if recorded != *possible {
                return Err(format!(
                    "roll {} had {possible} possible results, but {recorded} in the recording",
                    index + 1
                ));
            }
            Row::Roll {
                number: index + 1,
                possible: *possible,
                drawn,
                result: *result,
                stack: stack_of(index),
            }
        }
        Event::Draw { source, .. } => Row::Draws {
            ties: usize::from(*source == Source::Tie),
            targets: usize::from(*source == Source::Target),
        },
        Event::Named { id, value, .. } => Row::Named {
            id: *id,
            value: value.clone(),
        },
        Event::Unnamed { event, order, .. } => Row::Unnamed {
            event: event.clone(),
            order: order.clone(),
        },
        Event::Effect { trace, .. } => Row::Effect {
            trace: trace.clone(),
        },
        Event::Order { actions, .. } => Row::Order {
            actions: actions.clone(),
        },
        Event::Damage { trace, .. } => Row::Damage {
            trace: trace.clone(),
        },
        Event::Speed { trace, .. } => Row::Speed {
            trace: trace.clone(),
        },
        Event::Accuracy { trace, .. } => Row::Accuracy {
            trace: trace.clone(),
        },
    })
}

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

    /// What was chosen, for the step's heading, with each side's choice separated by
    /// `separator`. A step with no choice of either side's starts the battle, or, at the end,
    /// has only choices that were refused once it was over.
    #[must_use]
    pub fn heading(&self, separator: &str) -> String {
        let sided = |p1: &Option<String>, p2: &Option<String>| {
            [("p1", p1), ("p2", p2)]
                .into_iter()
                .filter_map(|(side, choice)| choice.as_ref().map(|c| format!("{side}: {c}")))
                .collect::<Vec<_>>()
        };
        let chosen = sided(&self.choices.p1, &self.choices.p2);
        if !chosen.is_empty() {
            return chosen.join(separator);
        }
        if self.choices.refused.is_empty() {
            return "the battle starts".to_owned();
        }
        let refused: Vec<_> = self
            .choices
            .refused
            .iter()
            .flat_map(|choice| sided(&choice.p1, &choice.p2))
            .collect();
        format!("refused after the end: {}", refused.join(separator))
    }
}

impl EngineStep {
    /// What the engine did, in a sentence. `verdict` is the view's.
    #[must_use]
    pub fn describe(&self, verdict: &Verdict) -> String {
        match self {
            Self::Played => "the same as Showdown".to_owned(),
            Self::Stopped { .. } => format!("stopped here: {verdict}"),
            Self::NotReached => "not reached: it stopped at an earlier step".to_owned(),
        }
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

/// A modifier in 4096ths, as a fraction: `5324/4096`, or `1.5` where that's exact.
#[must_use]
pub fn modifier(in4096: u32) -> String {
    match in4096 {
        m if m % 4096 == 0 => (m / 4096).to_string(),
        2048 => "0.5".to_owned(),
        3072 => "0.75".to_owned(),
        6144 => "1.5".to_owned(),
        m => format!("{m}/4096"),
    }
}

/// A roll's value in a few words, such as `p2b, p1a` for an order.
#[must_use]
pub fn roll_value(value: &RollValue) -> String {
    match value {
        RollValue::Order(order) => order
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(", "),
        RollValue::Pick(Pick::Position(position)) => position.to_string(),
        RollValue::Pick(Pick::Nothing) => "nothing".to_owned(),
        other => serde_json::to_string(other).unwrap_or_default(),
    }
}

/// Showdown's draws for ties and targets, in a few words.
#[must_use]
pub fn draws(ties: usize, targets: usize) -> String {
    let count = |n: usize, what: &str| match n {
        0 => None,
        1 => Some(format!("1 number for {what}")),
        n => Some(format!("{n} numbers for {what}")),
    };
    [count(ties, "ties"), count(targets, "targets")]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(", ")
}

/// What an effect did, in a few words.
#[must_use]
pub fn effect_did(effect: &EffectTrace) -> String {
    let mut did = Vec::new();
    if let Some(m) = effect.modifier {
        did.push(format!("modifier now ×{}", modifier(m)));
    }
    if let Some(returned) = &effect.returned {
        did.push(format!("returned {returned}"));
    }
    if effect.wrote {
        did.push("wrote to the log".to_owned());
    }
    if effect.drew {
        did.push("drew a number".to_owned());
    }
    did.join(", ")
}

/// An effect on a step of a calculation, for showing: what it is, whose, and what it
/// did, if that's known.
#[must_use]
pub fn step_effect(effect: &EffectTrace) -> String {
    let did = effect_did(effect);
    if did.is_empty() {
        format!("{} ({})", effect.effect, holder(effect))
    } else {
        format!("{} ({}): {did}", effect.effect, holder(effect))
    }
}

/// A step of a calculation in a few words: `stab 51 → 76 ×1.5`.
#[must_use]
pub fn step_in_words(step: &CalculationStep) -> String {
    let mut text = step.name.clone();
    if let Some(from) = &step.from {
        let _ = std::fmt::Write::write_fmt(&mut text, format_args!(" {from} →"));
    }
    let _ = std::fmt::Write::write_fmt(&mut text, format_args!(" {}", step.to));
    if let Some(m) = step.modifier {
        let _ = std::fmt::Write::write_fmt(&mut text, format_args!(" ×{}", modifier(m)));
    }
    if let Some(stage) = step.stage {
        let _ = std::fmt::Write::write_fmt(&mut text, format_args!(" stage {stage:+}"));
    }
    text
}

/// Who has an effect, for showing: `p1a`, `p1`, or `field`.
#[must_use]
pub fn holder(effect: &EffectTrace) -> &str {
    effect.holder.as_deref().unwrap_or("field")
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::check;
    use crate::recording::OneSidedChoice;
    use crate::recording::tests::example;
    use crate::verdict::tests::{failed, unported};

    /// The example recording's trace, written by `parity/harness/src/view.ts` from
    /// the files in `tests/example/`.
    pub(crate) fn traced() -> (Scenario, Recording, Trace) {
        let (scenario, recording) = example();
        let trace = serde_json::from_str(include_str!("../tests/example/trace.json")).unwrap();
        (scenario, recording, trace)
    }

    /// A view of a battle, with the checker's verdict on it.
    pub(crate) fn view_of(
        scenario: &Scenario,
        recording: &Recording,
        trace: &Trace,
    ) -> Result<View, String> {
        let (outcome, engine) = check::check_traced(scenario, recording);
        let about = About {
            name: "example",
            outcome: &outcome,
            engine: &engine,
        };
        build(&about, scenario, recording, trace)
    }

    /// The view of the example, where Showdown has the first of player 2's Pokémon
    /// one point faster than the engine does.
    pub(crate) fn view_with_a_different_speed() -> View {
        let (scenario, mut recording, trace) = traced();
        let pokemon = recording.setup.sides[1].pokemon[0].as_mut().unwrap();
        *pokemon.stats.get_mut("spe").unwrap() += 1;
        view_of(&scenario, &recording, &trace).unwrap()
    }

    /// The view of the example.
    pub(crate) fn view() -> View {
        let (scenario, recording, trace) = traced();
        view_of(&scenario, &recording, &trace).unwrap()
    }

    #[test]
    fn every_line_and_roll_is_kept_in_order() {
        let (_, recording, _) = traced();
        let view = view();
        for (step, recorded) in view.steps.iter().zip(&recording.steps) {
            let lines: Vec<_> = step
                .rows
                .iter()
                .filter_map(|row| match row {
                    Row::Line { text, .. } => Some(text.clone()),
                    _ => None,
                })
                .collect();
            assert_eq!(lines, recorded.log);
            let rolls: Vec<_> = step
                .rows
                .iter()
                .filter_map(|row| match row {
                    Row::Roll {
                        possible, drawn, ..
                    } => Some(Roll(*possible, *drawn)),
                    _ => None,
                })
                .collect();
            assert_eq!(rolls, recorded.rolls);
            assert!(matches!(step.rows.last(), Some(Row::State { .. })));
        }
    }

    #[test]
    fn damage_comes_between_the_move_and_the_damage_line() {
        let view = view();
        let rows = &view.steps.last().unwrap().rows;
        let at = rows
            .iter()
            .position(|row| matches!(row, Row::Damage { .. }))
            .expect("the last step has damage");
        let before = rows[..at].iter().rev().find_map(|row| match row {
            Row::Line { text, .. } => Some(text.as_str()),
            _ => None,
        });
        assert!(before.unwrap().starts_with("|move|"), "{before:?}");
        let Row::Damage { trace } = &rows[at] else {
            unreachable!()
        };
        assert!(trace.adds_up);
        assert!(trace.steps.iter().any(|step| step.name == "random"));
    }

    #[test]
    fn a_step_heading_says_what_was_chosen_or_refused() {
        let mut step = view().steps[1].clone();
        assert!(step.heading(", ").starts_with("p1: "));
        step.choices = Choices::default();
        assert_eq!(step.heading(", "), "the battle starts");
        step.choices.refused = vec![
            OneSidedChoice {
                p1: Some("move 1".to_owned()),
                ..OneSidedChoice::default()
            },
            OneSidedChoice {
                p2: Some("move 2".to_owned()),
                ..OneSidedChoice::default()
            },
        ];
        assert_eq!(
            step.heading(" · "),
            "refused after the end: p1: move 1 · p2: move 2"
        );
    }

    #[test]
    fn each_step_says_what_the_engine_did_with_it() {
        // The engine starts the battle, then stops at the first attack.
        let view = view();
        assert_eq!(view.steps[0].engine, EngineStep::Played);
        assert_eq!(view.steps[1].engine, EngineStep::Played);
        assert_eq!(view.steps[2].engine, EngineStep::Stopped { log: None });
        assert_eq!(
            view.verdict,
            unported("attacks that hit more than one Pokémon")
        );
        assert_eq!(
            view.steps[2].engine.describe(&view.verdict),
            "stopped here: unported: attacks that hit more than one Pokémon"
        );
        let (scenario, recording, trace) = traced();
        let outcome = Outcome {
            verdict: unported("Protect"),
            lines: 30,
            of_lines: 60,
            steps: 1,
            step: Some(1),
            engine_log: None,
        };
        let about = About {
            name: "example",
            outcome: &outcome,
            engine: &[],
        };
        let view = build(&about, &scenario, &recording, &trace).unwrap();
        let engine: Vec<_> = view.steps.iter().map(|step| step.engine.clone()).collect();
        assert_eq!(engine[0], EngineStep::Played);
        assert_eq!(engine[1], EngineStep::Stopped { log: None });
        assert_eq!(engine[2], EngineStep::NotReached);
    }

    #[test]
    fn a_step_is_reached_only_if_the_battle_could_be_set_up() {
        let outcome = |steps, step| Outcome {
            verdict: failed(None, "the engine can't set it up"),
            lines: 0,
            of_lines: 60,
            steps,
            step,
            engine_log: None,
        };
        // Wrong before the battle: no step was reached.
        let engine = engine_steps(&outcome(0, None), 3);
        assert!(engine.iter().all(|step| *step == EngineStep::NotReached));
        // Wrong only after the last step, such as only one of them being over.
        let engine = engine_steps(&outcome(3, None), 3);
        assert!(engine.iter().all(|step| *step == EngineStep::Played));
    }

    /// The example's view, as if the engine had first differed at a roll in the last step,
    /// where Showdown had `showdown`.
    fn view_differing_at_roll(number: usize, showdown: Value) -> View {
        let (scenario, recording, trace) = traced();
        let outcome = Outcome {
            verdict: Verdict::Mismatch(Mismatch::Difference(Difference {
                place: Place::Step {
                    index: 2,
                    part: Part::Roll(number),
                },
                showdown,
                engine: Value::Roll(Roll(100, 0)),
                before: Vec::new(),
            })),
            lines: 0,
            of_lines: 60,
            steps: 2,
            step: Some(2),
            engine_log: None,
        };
        let about = About {
            name: "example",
            outcome: &outcome,
            engine: &[],
        };
        build(&about, &scenario, &recording, &trace).unwrap()
    }

    /// The stack traces of a view's rolls, by their numbers.
    fn stacks_of(view: &View) -> Vec<(usize, Vec<StackFrame>)> {
        let rows = view.steps.iter().flat_map(|step| &step.rows);
        rows.filter_map(|row| match row {
            Row::Roll {
                number,
                stack: Some(stack),
                ..
            } => Some((*number, stack.clone())),
            _ => None,
        })
        .collect()
    }

    /// The example's view, as if the engine had first differed at its first roll, which is
    /// for accuracy.
    pub(crate) fn view_differing_at_accuracy() -> View {
        let (_, recording, _) = traced();
        view_differing_at_roll(1, Value::Roll(recording.steps[2].rolls[0]))
    }

    #[test]
    fn only_the_roll_that_differs_has_showdowns_stack_trace() {
        let stacks = stacks_of(&view_differing_at_accuracy());
        assert_eq!(stacks.len(), 1);
        let (number, stack) = &stacks[0];
        assert_eq!(*number, 1);
        let calls: Vec<_> = stack.iter().map(|frame| frame.call.as_str()).collect();
        assert_eq!(
            calls[..3],
            [
                "PRNG.randomChance",
                "Battle.randomChance",
                "BattleActions.hitStepAccuracy"
            ]
        );
        assert!(stack.iter().all(|frame| frame.file.starts_with("sim/")));
        // None where the roll isn't Showdown's, nor where the engine differs at something else.
        assert!(stacks_of(&view_differing_at_roll(16, Value::Nothing)).is_empty());
        assert!(stacks_of(&view()).is_empty());
    }

    #[test]
    fn a_view_without_a_stack_trace_is_written_as_before() {
        let text = serde_json::to_string(&view()).unwrap();
        assert!(!text.contains("\"stack\""));
    }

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

    #[test]
    fn a_trace_of_another_battle_is_refused() {
        let (scenario, mut recording, trace) = traced();
        recording.steps.pop();
        assert!(view_of(&scenario, &recording, &trace).is_err());
        let (_, mut recording, _) = traced();
        let step = recording.steps.iter_mut().find(|s| !s.rolls.is_empty());
        step.unwrap().rolls[0].0 += 1;
        let why = view_of(&scenario, &recording, &trace).unwrap_err();
        assert!(why.contains("possible results"), "{why}");
    }

    #[test]
    fn a_view_is_read_and_written_the_same() {
        let view = view();
        let text = serde_json::to_string(&view).unwrap();
        assert_eq!(serde_json::from_str::<View>(&text).unwrap(), view);
    }

    #[test]
    fn draws_are_counted_in_words() {
        assert_eq!(draws(0, 2), "2 numbers for targets");
        assert_eq!(draws(1, 3), "1 number for ties, 3 numbers for targets");
    }

    #[test]
    fn modifiers_are_shown_as_fractions_of_4096() {
        assert_eq!(modifier(5324), "5324/4096");
        assert_eq!(modifier(6144), "1.5");
        assert_eq!(modifier(4096), "1");
    }
}
