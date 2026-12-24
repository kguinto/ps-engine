//! What a check keeps of what the engine did, to show when a step differs or can't be
//! compared.
//!
//! [`Progress`] is how far [`crate::check`] has got in a recording. When a step stops
//! it takes a [`Shown`]: the engine's log of that step in Showdown's form, its trace,
//! and whether it stopped partway with an error. The log is written with the state
//! before the step where the step didn't finish, since that has what can't change in
//! it, such as names. This is only for showing: nothing here decides a verdict.

use ps_engine::{BattleState, StepOutput, StoppedStep};

use crate::engine_events::{self, EngineEvent};
use crate::showdown;

/// How far a check has got.
#[derive(Default)]
pub(crate) struct Progress<'a> {
    /// The engine's trace of each step, if it's wanted.
    pub(crate) traces: Option<&'a mut Vec<Vec<EngineEvent>>>,
    /// Lines of the log in the steps that matched.
    pub(crate) lines: usize,
    /// Steps that matched.
    pub(crate) steps: usize,
    /// The step being played, if any.
    pub(crate) step: Option<usize>,
    /// The engine's log of a step that differs, or that it stopped at.
    pub(crate) engine_log: Option<Vec<String>>,
    /// Whether the engine stopped partway through that step.
    pub(crate) engine_partway: bool,
}

impl Progress<'_> {
    /// Keeps what the engine did in the step it stopped at, to show.
    pub(crate) fn stopped(&mut self, shown: Shown) {
        if let Some(traces) = self.traces.as_deref_mut() {
            traces.push(shown.trace);
        }
        self.engine_log = shown.log;
        self.engine_partway = shown.partway;
    }
}

/// What the engine did in a step that couldn't be compared, to show.
pub(crate) struct Shown {
    /// Its log in Showdown's form, unless the checker can't write it.
    pub(crate) log: Option<Vec<String>>,
    /// Its trace.
    pub(crate) trace: Vec<EngineEvent>,
    /// Whether it stopped partway, with an error.
    pub(crate) partway: bool,
}

impl Shown {
    /// What a step that returned an error did before it stopped. Its log is written
    /// with the state before the step, which has what can't change in it, such as names.
    /// One that stopped before doing anything, such as at a choice it doesn't support,
    /// has nothing to show.
    pub(crate) fn partway(stopped: &StoppedStep, before: &BattleState) -> Self {
        if stopped.log.is_empty() && stopped.trace.is_empty() {
            return Self {
                log: None,
                trace: Vec::new(),
                partway: false,
            };
        }
        Self {
            log: showdown::log::lines(&stopped.log, before).ok(),
            trace: engine_events::events(&stopped.log, &stopped.rolls, &stopped.trace),
            partway: true,
        }
    }

    /// What a step the engine finished did.
    pub(crate) fn finished(output: &StepOutput) -> Self {
        Self {
            log: showdown::log::lines(&output.log, &output.state).ok(),
            trace: engine_events::events(&output.log, &output.rolls, &output.trace),
            partway: false,
        }
    }
}
