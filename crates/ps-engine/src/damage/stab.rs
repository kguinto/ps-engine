//! The same-type bonus of a hit: half again when the move's type is one of its user's,
//! then Showdown's `ModifySTAB` event, run by the event runner (`event_runner.rs`).
//!
//! The event asks the user's effects (`onModifySTAB`), as Adaptability's, which make the
//! bonus double instead. Each handler's answer takes the place of the bonus so far,
//! rather than chaining with it, as Showdown's relay value does, and the bonus is
//! applied once, as a modifier in 4096ths. A typeless move, such as Struggle, gets none
//! and asks nothing, as Showdown skips the step for the `???` type. Only the user's
//! ability has a handler in Champions, so no two can tie, and the event has no roll name
//! ([`Battle::run_untied_event`]). `damage.rs` uses it, and the trace shows it as the
//! `stab` step.

use std::ops::ControlFlow;

use super::Hit;
use super::steps::{Step, Steps};
use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::event_runner;
use crate::{Handler, PokemonId, StepError};

/// How an effect changes the same-type bonus of its holder's hit, with its priority:
/// higher goes first.
#[derive(Clone, Copy)]
pub(crate) struct ModifyStab {
    /// Showdown's `onModifySTABPriority`, which no effect in Champions sets.
    pub priority: i8,
    /// The bonus it gives in place of the bonus so far, if it changes it, called with
    /// the holder, the hit and the bonus so far: half again for a move of one of the
    /// user's types, else none.
    pub run: fn(&Battle<'_>, PokemonId, &Hit<'_>, Modifier) -> Option<Modifier>,
}

/// The damage after the same-type bonus.
///
/// # Errors
///
/// If two handlers tie, which none ported can.
pub(super) fn stab(
    battle: &mut Battle<'_>,
    hit: &Hit<'_>,
    damage: u32,
    steps: &mut Steps,
) -> Result<u32, StepError> {
    let Some(kind) = hit.kind() else {
        steps.push(Step::new("stab", Some(damage), damage));
        return Ok(damage);
    };
    let mut bonus = if battle.state.pokemon(hit.user).types().contains(&kind) {
        Modifier::ONE_AND_A_HALF
    } else {
        Modifier::ONE
    };
    let found = event_runner::on_pokemon(battle, hit.user, Handler::ModifyStab, |hooks| {
        hooks.modify_stab.map(|hook| (hook.priority, hook.run))
    });
    let mut effects = Vec::new();
    battle.run_untied_event(found, |battle, handler| {
        let holder = handler
            .pokemon()
            .expect("only the user's effects are asked");
        if let Some(to) = (handler.hook)(battle, holder, hit, bonus) {
            bonus = to;
            effects.push(handler.effect);
        }
        Ok(ControlFlow::Continue(()))
    })?;
    let after = bonus.apply(damage);
    let step = Step::new("stab", Some(damage), after).with(effects);
    steps.push(if bonus == Modifier::ONE {
        step
    } else {
        step.by(bonus)
    });
    Ok(after)
}
