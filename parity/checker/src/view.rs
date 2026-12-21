//! The parity viewer: one battle laid out step by step, for finding out why the
//! engine and Showdown part ways.
//!
//! [`build`] puts a recording and its trace together into a [`View`]: for each step,
//! the log lines in order, with everything that happened between them placed just
//! above the line that followed it. That's rolls, ties and targets, effects that did
//! something, the order moves were put in, and damage calculations step by step. The
//! requests and state come at the end. A view is data, so it can be saved and drawn
//! later: [`html`] makes a page and [`text`] a terminal view. [`summary`] says it in
//! words.
//!
//! Before the steps, a view shows each Pokémon as the battle begins, Showdown's and
//! the engine's side by side: the stats, HP, PP, item and ability the engine works out
//! when it sets a battle up. That's [`Setup`], made in `view/setup.rs`.
//!
//! Each step says what the engine did with it ([`EngineStep`]): played it the same, stopped
//! there or first differed there, perhaps with its own log, or never got there. A page shows
//! that log beside Showdown's, with what differs marked. Until the engine can finish a step,
//! there's none to show.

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

use crate::check::{Outcome, Verdict};
use crate::recording::{Choices, Recording, Requests, Roll, Scenario, Snapshot};
use crate::trace::{ActionTrace, DamageTrace, EffectTrace, Event, Source, Trace};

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
    /// The checker's verdict, as its first line.
    pub verdict: String,
    /// The rest of the checker's verdict, such as where the battles differ.
    pub detail: Option<String>,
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
}

/// What the engine did with a step.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum EngineStep {
    /// It played the step the same as Showdown, so its log is the same too.
    Played,
    /// It stopped here, or first differed here.
    Stopped {
        /// The checker's verdict.
        why: String,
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
}

/// A verdict as text: its first line says what kind it is.
#[must_use]
pub fn verdict_text(verdict: &Verdict) -> String {
    match verdict {
        Verdict::Match => "match".to_owned(),
        Verdict::Mismatch(why) => format!("mismatch: {why}"),
        Verdict::Unported(what) => format!("unported: {what}"),
    }
}

/// What the engine did with each step, from where the checker's verdict is. If it
/// went wrong before the battle, it reached no step, and the reason is at the top.
fn engine_steps(outcome: &Outcome, verdict: &str, count: usize) -> Vec<EngineStep> {
    (0..count)
        .map(|index| {
            if index < outcome.steps {
                EngineStep::Played
            } else if outcome.step == Some(index) {
                EngineStep::Stopped {
                    why: verdict.to_owned(),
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
    let verdict = verdict_text(&about.outcome.verdict);
    let engine = engine_steps(about.outcome, &verdict, recording.steps.len());
    let steps = recording
        .steps
        .iter()
        .zip(&trace.steps)
        .zip(engine)
        .enumerate()
        .map(|(index, ((step, traced), engine))| {
            let rows = rows(&step.log, &step.rolls, &traced.events)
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
            })
        })
        .collect::<Result<_, String>>()?;
    let setup = setup::setup(scenario, &recording.setup);
    let mut verdict = verdict.lines();
    let first = verdict.next().unwrap_or_default().to_owned();
    let rest: Vec<_> = verdict.collect();
    Ok(View {
        name: about.name.to_owned(),
        about: scenario.about.clone(),
        regulation: scenario.regulation.to_string(),
        patch: scenario.patch.map(|patch| patch.to_string()),
        showdown: recording.showdown.clone(),
        verdict: first,
        detail: (!rest.is_empty()).then(|| rest.join("\n")),
        setup,
        steps,
    })
}

/// A step's log, with its events placed above the lines that followed them.
fn rows(log: &[String], rolls: &[Roll], events: &[Event]) -> Result<Vec<Row>, String> {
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
            add(&mut rows, row(event, rolls)?);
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

fn row(event: &Event, rolls: &[Roll]) -> Result<Row, String> {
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
    })
}

impl EngineStep {
    /// What the engine did, in a sentence.
    #[must_use]
    pub fn describe(&self) -> String {
        match self {
            Self::Played => "the same as Showdown".to_owned(),
            Self::Stopped { why, .. } => format!("stopped here: {why}"),
            Self::NotReached => "not reached: it stopped at an earlier step".to_owned(),
        }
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

/// Who has an effect, for showing: `p1a`, `p1`, or `field`.
#[must_use]
pub fn holder(effect: &EffectTrace) -> &str {
    effect.holder.as_deref().unwrap_or("field")
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::check;
    use crate::recording::tests::example;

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
        let outcome = check::check(scenario, recording);
        let about = About {
            name: "example",
            outcome: &outcome,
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
    fn the_verdict_is_split_into_its_first_line_and_the_rest() {
        let (scenario, recording, trace) = traced();
        let outcome = Outcome {
            verdict: Verdict::Mismatch(
                "step 2, log 4\n    showdown: a\n    engine:   b".to_owned(),
            ),
            lines: 0,
            of_lines: 1,
            steps: 2,
            step: Some(2),
            engine_log: None,
        };
        let about = About {
            name: "example",
            outcome: &outcome,
        };
        let view = build(&about, &scenario, &recording, &trace).unwrap();
        assert_eq!(view.verdict, "mismatch: step 2, log 4");
        assert_eq!(
            view.detail.as_deref(),
            Some("    showdown: a\n    engine:   b")
        );
    }

    #[test]
    fn each_step_says_what_the_engine_did_with_it() {
        // The engine can't start a battle yet, so it stops at the first step.
        let view = view();
        assert_eq!(
            view.steps[0].engine,
            EngineStep::Stopped {
                why: "unported: battle start".to_owned(),
                log: None,
            }
        );
        assert!(
            view.steps[1..]
                .iter()
                .all(|step| step.engine == EngineStep::NotReached)
        );
        let (scenario, recording, trace) = traced();
        let outcome = Outcome {
            verdict: Verdict::Unported("Protect".to_owned()),
            lines: 30,
            of_lines: 60,
            steps: 1,
            step: Some(1),
            engine_log: None,
        };
        let about = About {
            name: "example",
            outcome: &outcome,
        };
        let view = build(&about, &scenario, &recording, &trace).unwrap();
        let engine: Vec<_> = view.steps.iter().map(|step| step.engine.clone()).collect();
        assert_eq!(engine[0], EngineStep::Played);
        assert!(
            matches!(&engine[1], EngineStep::Stopped { why, .. } if why == "unported: Protect")
        );
        assert_eq!(engine[2], EngineStep::NotReached);
    }

    #[test]
    fn a_step_is_reached_only_if_the_battle_could_be_set_up() {
        let outcome = |steps, step| Outcome {
            verdict: Verdict::Mismatch("setup, p2's Pokémon 1 /stats/spe".to_owned()),
            lines: 0,
            of_lines: 60,
            steps,
            step,
            engine_log: None,
        };
        // Wrong before the battle: no step was reached.
        let engine = engine_steps(&outcome(0, None), "mismatch", 3);
        assert!(engine.iter().all(|step| *step == EngineStep::NotReached));
        // Wrong only after the last step, such as only one of them being over.
        let engine = engine_steps(&outcome(3, None), "mismatch", 3);
        assert!(engine.iter().all(|step| *step == EngineStep::Played));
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
