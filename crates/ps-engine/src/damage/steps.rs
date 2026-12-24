//! The steps of a damage calculation, for the step's trace: each with its value in and
//! out, its multiplier or stage, and the effects that changed it. `damage.rs` pushes
//! them as it works the damage out, and they're kept only when the trace is on, so a
//! step without a trace keeps nothing.

use crate::arithmetic::Modifier;
use crate::{CalculationStep, Effect};

/// The steps of a calculation, kept only when the trace is on.
pub(super) struct Steps(pub(super) Option<Vec<CalculationStep>>);

impl Steps {
    pub(super) fn push(&mut self, step: Step) {
        if let Some(steps) = &mut self.0 {
            steps.push(CalculationStep {
                name: step.name,
                from: step.from,
                to: step.to,
                modifier: step.modifier.map(Modifier::in_4096ths),
                stage: step.stage,
                effects: step.effects,
            });
        }
    }

    /// Whether they're kept, for work that's only needed for them.
    pub(super) const fn kept(&self) -> bool {
        self.0.is_some()
    }
}

/// A step, before it's kept.
pub(super) struct Step {
    name: &'static str,
    from: Option<u32>,
    to: u32,
    modifier: Option<Modifier>,
    stage: Option<i8>,
    effects: Vec<Effect>,
}

impl Step {
    pub(super) const fn new(name: &'static str, from: Option<u32>, to: u32) -> Self {
        Self {
            name,
            from,
            to,
            modifier: None,
            stage: None,
            effects: Vec::new(),
        }
    }

    pub(super) fn by(mut self, modifier: Modifier) -> Self {
        self.modifier = Some(modifier);
        self
    }

    pub(super) const fn at_stage(mut self, stage: i8) -> Self {
        self.stage = Some(stage);
        self
    }

    pub(super) fn with(mut self, effects: Vec<Effect>) -> Self {
        self.effects = effects;
        self
    }
}

/// A step that multiplies, with the effects that changed it. One that changed nothing
/// has no multiplier, as in Showdown's trace.
pub(super) fn changed(
    name: &'static str,
    from: u32,
    to: u32,
    modifier: Modifier,
    effects: Vec<Effect>,
) -> Step {
    let step = Step::new(name, Some(from), to).with(effects);
    if modifier == Modifier::ONE {
        step
    } else {
        step.by(modifier)
    }
}
