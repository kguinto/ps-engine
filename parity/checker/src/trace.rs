//! What the harness writes down when it traces a recording on Showdown, for the
//! parity viewer: where in the log each number was drawn and each tie was named,
//! Showdown's stack trace for each roll, which effects did something, the order moves
//! were put in, and each damage calculation step by step.
//!
//! The types match those in `parity/harness/src/scenario.ts`. Both sides refuse fields
//! they don't know, so the two can't drift apart unnoticed.
//!
//! A position, `at`, is the number of the step's log lines written before the event,
//! so 0 is before its first line.

use ps_engine::{RollId, RollValue};
use serde::{Deserialize, Serialize};
use serde_json::{Number, Value};

/// A recording, traced.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trace {
    /// The Showdown commit it was traced on.
    pub showdown: String,
    /// One for each step of the recording.
    pub steps: Vec<StepTrace>,
    /// Showdown's stack traces for rolls, each once, innermost frame first. A roll refers to
    /// its own by its place here.
    pub stacks: Vec<Vec<StackFrame>>,
}

/// A call in Showdown's code, from a stack trace.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StackFrame {
    /// The function, as V8 names it, such as `BattleActions.hitStepAccuracy`.
    pub call: String,
    /// The file of Showdown's source, such as `sim/battle-actions.ts`.
    pub file: String,
    /// The line in it.
    pub line: u32,
}

/// One step's events, in the order they happened.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StepTrace {
    /// The events.
    pub events: Vec<Event>,
    /// How many times an effect's handler ran and changed nothing. Those aren't kept.
    pub quiet: usize,
}

/// Something that happened during a step.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Event {
    /// A number was drawn.
    Draw {
        /// Where in the log.
        at: usize,
        /// What it was for.
        source: Source,
        /// How many results were possible.
        possible: u32,
        /// The result.
        result: u32,
        /// For a roll, its place in the step's rolls.
        roll: Option<usize>,
        /// For a roll, Showdown's stack trace when it was made, as its place in the trace's
        /// `stacks`.
        stack: Option<usize>,
    },
    /// A tie's order or a random target was named.
    Named {
        /// Where in the log.
        at: usize,
        /// Its name.
        id: RollId,
        /// The order, or the target.
        value: RollValue,
    },
    /// A tie that has no name was broken.
    Unnamed {
        /// Where in the log.
        at: usize,
        /// Showdown's event.
        event: String,
        /// What was tied, in Showdown's order.
        order: Vec<String>,
    },
    /// An effect did something.
    Effect {
        /// Where in the log.
        at: usize,
        /// The effect, and what it did.
        trace: EffectTrace,
    },
    /// Showdown put moves in order.
    Order {
        /// Where in the log.
        at: usize,
        /// The moves, first to last.
        actions: Vec<ActionTrace>,
    },
    /// A damage calculation.
    Damage {
        /// Where in the log: after the calculation ended.
        at: usize,
        /// The calculation.
        trace: DamageTrace,
    },
    /// A Pokémon's speed was worked out, and it changed.
    Speed {
        /// Where in the log.
        at: usize,
        /// The calculation.
        trace: SpeedTrace,
    },
    /// A move's accuracy was worked out.
    Accuracy {
        /// Where in the log: before the number drawn for it.
        at: usize,
        /// The calculation.
        trace: AccuracyTrace,
    },
}

impl Event {
    /// Where in the step's log it happened.
    #[must_use]
    pub fn at(&self) -> usize {
        match self {
            Self::Draw { at, .. }
            | Self::Named { at, .. }
            | Self::Unnamed { at, .. }
            | Self::Effect { at, .. }
            | Self::Order { at, .. }
            | Self::Damage { at, .. }
            | Self::Speed { at, .. }
            | Self::Accuracy { at, .. } => *at,
        }
    }
}

/// What a number was drawn for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// A roll the engine makes too.
    Roll,
    /// Breaking a tie, which the engine is given by name.
    Tie,
    /// Picking a random target, which the engine is given by name.
    Target,
}

/// What an effect's handler did.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EffectTrace {
    /// Such as `item:lifeorb` or `move:tailwind`: the names coverage uses.
    pub effect: String,
    /// Where its holder is, such as `p1a`; `p1` for a side; `None` for the field.
    pub holder: Option<String>,
    /// Showdown's event, such as `ModifyDamage`, or a callback, such as `damageCallback`.
    pub event: String,
    /// The event's modifier once the handler had run, in 4096ths, if it changed.
    pub modifier: Option<u32>,
    /// What it returned, as JSON, if that was something new.
    pub returned: Option<String>,
    /// Whether it wrote to the log.
    pub wrote: bool,
    /// Whether it drew a number.
    pub drew: bool,
}

/// One move in the order Showdown put them in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActionTrace {
    /// Where its user is.
    pub who: String,
    /// The move.
    #[serde(rename = "move")]
    pub move_id: String,
    /// Its priority, with any fraction for going first or last, such as Quick
    /// Claw's 0.1. Only shown, so it isn't turned into a whole number.
    pub priority: Number,
    /// The speed it was sorted by.
    pub speed: i32,
}

/// A damage calculation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DamageTrace {
    /// Where the user is.
    pub user: String,
    /// The move.
    #[serde(rename = "move")]
    pub move_id: String,
    /// Where the target is.
    pub target: String,
    /// The damage, or `false` or `null` when the move did nothing to the target.
    pub result: Value,
    /// Whether it was a critical hit.
    pub crit: bool,
    /// Each step, in order.
    pub steps: Vec<CalculationStep>,
    /// Whether each step of the damage itself starts where the one before ended, and
    /// the last ends at the result.
    pub adds_up: bool,
}

/// How a Pokémon's speed was worked out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpeedTrace {
    /// Where it is.
    pub who: String,
    /// The speed it's sorted by, which Trick Room makes negative.
    pub result: i32,
    /// Each step, in order.
    pub steps: Vec<CalculationStep>,
    /// Whether each step starts where the one before ended, and the last ends at the result.
    pub adds_up: bool,
}

/// How a move's accuracy against one target was worked out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccuracyTrace {
    /// Where the user is.
    pub user: String,
    /// The move.
    #[serde(rename = "move")]
    pub move_id: String,
    /// Where the target is.
    pub target: String,
    /// Out of 100, or `true` when it can't miss.
    pub result: Value,
    /// Each step, in order.
    pub steps: Vec<CalculationStep>,
    /// Whether each step starts where the one before ended, and the last ends at the result.
    pub adds_up: bool,
}

/// One step of a calculation: damage, speed or accuracy.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CalculationStep {
    /// Such as `base-power` or `final`.
    pub name: String,
    /// The value going in, for steps that change one.
    /// Accuracy can be a fraction between steps.
    pub from: Option<Number>,
    /// The value coming out: usually a number, but sometimes `false` or `null`.
    pub to: Value,
    /// The multiplier, in 4096ths, for steps that multiply.
    pub modifier: Option<u32>,
    /// A stat stage, or for `type`, how many times the damage was doubled (negative:
    /// halved).
    pub stage: Option<i32>,
    /// Effects that changed this step.
    pub effects: Vec<EffectTrace>,
}
