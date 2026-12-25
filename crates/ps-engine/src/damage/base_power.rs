//! The power of an attack, after the effects that change it: Showdown's `BasePower`
//! event, run by the event runner (`event_runner.rs`).
//!
//! The handlers are the user's effects' (`onBasePower`), with its conditions', such as
//! a gem's, Helping Hand's and Charge's, those of the user and its allies
//! (`onAllyBasePower`, as Steely Spirit has), anyone's (`onAnyBasePower`, as Fairy Aura
//! has) and the terrain's. Each multiplier is chained in turn, and a hook is given the chain
//! so far, which Technician reads, as Showdown's `this.event.modifier`. The result is
//! applied once. The power before it is at least 1, but the result can round down to
//! 0, as a power of 1 halved does: the attack then does no damage, as Showdown's
//! `getDamage` returns 0 there. `damage.rs` uses it, and the trace shows it as the
//! `base-power` step.

use std::ops::ControlFlow;

use super::Hit;
use super::steps::{Steps, changed};
use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::event_runner;
use crate::{Handler, Question, StepError};

/// The move's power, after effects that change it, as Showdown's `BasePower` event:
/// each effect's multiplier is chained in order, and the result applied once.
///
/// # Errors
///
/// If a handler returns one, or a tie between handlers can't be rolled.
pub(super) fn base_power(
    battle: &mut Battle<'_>,
    hit: &Hit<'_>,
    steps: &mut Steps,
) -> Result<u32, StepError> {
    let mut found = event_runner::on_pokemon(battle, hit.user, Handler::BasePower, |hooks| {
        hooks.base_power.map(|hook| (hook.priority, hook.run))
    });
    // Showdown's `onAlly` handlers are found on the user and its allies alike.
    for holder in battle.allies_and_self(hit.user) {
        found.extend(event_runner::on_pokemon(
            battle,
            holder,
            Handler::AllyBasePower,
            |hooks| hooks.ally_base_power.map(|hook| (hook.priority, hook.run)),
        ));
    }
    for (_, holder) in battle.state.active() {
        if !battle.fainted(holder) {
            found.extend(event_runner::on_pokemon(
                battle,
                holder,
                Handler::AnyBasePower,
                |hooks| hooks.any_base_power.map(|hook| (hook.priority, hook.run)),
            ));
        }
    }
    // Showdown would also find the attacker's side's conditions' `onBasePower`, and any
    // side's `onAnyBasePower`, but no side's condition has either, so no side's
    // conditions are asked. One that gets one needs `on_side` here.
    found.extend(event_runner::on_field(
        &battle.state,
        Handler::BasePower,
        |hooks| hooks.base_power.map(|hook| (hook.priority, hook.run)),
    ));
    let mut modifier = Modifier::ONE;
    let mut effects = Vec::new();
    let name = hit.roll(battle, Question::PowerOrder);
    battle.run_event(name, found, |battle, handler| {
        if let Some(by) = (handler.hook)(battle, handler.holder, hit, modifier)? {
            modifier = modifier.chain(by);
            effects.push(handler.effect);
        }
        Ok(ControlFlow::Continue(()))
    })?;
    // A move's own code can work out its power, as Triple Axel's grows with each hit.
    // Showdown makes it at least 1 before the event (`clampIntRange`), but not after:
    // a result of 0 means no damage.
    let base = hit
        .usable
        .attack
        .and_then(|hooks| hooks.power)
        .map_or(hit.usable.data.base_power, |power| power(battle, hit))
        .max(1);
    let power = modifier.apply(base);
    steps.push(changed("base-power", base, power, modifier, effects));
    Ok(power)
}
