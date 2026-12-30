//! The power of an attack, after the effects that change it: Showdown's `BasePower`
//! event, run by the event runner (`event_runner.rs`).
//!
//! The handlers are the move's own (`onBasePower`, as Facade's, held by the user and
//! sorted with the rest: see the event runner's "The move's own handler"), the user's
//! effects' (`onBasePower`), with its conditions', such as a gem's, Helping Hand's and
//! Charge's, those of the user and its allies (`onAllyBasePower`, as Steely Spirit
//! has), the target's (`onSourceBasePower`, as Dry Skin has), anyone's with HP left
//! (`onAnyBasePower`, as Fairy Aura has; `event_holders.rs`) and the terrain's. Each multiplier is chained
//! in turn, and a hook is given the chain so far, which Technician reads, as
//! Showdown's `this.event.modifier`. The result is applied once. The power it starts
//! from is the move's own, worked out before the critical hit is rolled
//! ([`starting_power`]), as Showdown's `basePowerCallback` is. It's at least 1 (a move
//! whose code works out 0 isn't ported), but the result can round down to 0, as a
//! power of 1 halved does: the attack then does no damage, as Showdown's `getDamage`
//! returns 0 there. `damage.rs` uses it, and the trace shows it as the `base-power`
//! step.

use std::borrow::Cow;
use std::ops::ControlFlow;

use super::Hit;
use super::steps::{Steps, changed};
use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::effects::PowerSoFar;
use crate::{Handler, Question, StepError};
use crate::{event_runner, moves};

/// The move's power, after effects that change it, as Showdown's `BasePower` event:
/// each effect's multiplier is chained in order, and the result applied once.
///
/// # Errors
///
/// If a handler returns one, or a tie between handlers can't be rolled.
pub(super) fn base_power(
    battle: &mut Battle<'_>,
    hit: &Hit<'_>,
    base: u32,
    steps: &mut Steps,
) -> Result<u32, StepError> {
    let mut found = Vec::new();
    // Showdown runs the event with `onEffect`, so the move's own handler is sorted with
    // the rest, held by the user.
    if let Some(hook) = moves::events(hit.usable.id).base_power {
        found.push(event_runner::move_handler(
            &battle.state,
            hit.usable.id,
            hit.user,
            Handler::BasePower,
            hook.priority,
            hook.run,
        ));
    }
    // The event is on the user, with the target as its source.
    let holders = battle.event_holders(hit.user, Some(hit.target));
    if holders.own {
        found.extend(event_runner::on_pokemon(
            battle,
            hit.user,
            Handler::BasePower,
            |hooks| hooks.base_power.map(|hook| (hook.priority, hook.run)),
        ));
    }
    // Showdown's `onAlly` handlers are found on the user and its allies alike.
    for &holder in &holders.allies {
        found.extend(event_runner::on_pokemon(
            battle,
            holder,
            Handler::AllyBasePower,
            |hooks| hooks.ally_base_power.map(|hook| (hook.priority, hook.run)),
        ));
    }
    // Showdown's `onSource` handlers are found on the event's source, which for this
    // event is the target.
    found.extend(event_runner::on_pokemon(
        battle,
        hit.target,
        Handler::SourceBasePower,
        |hooks| {
            hooks
                .source_base_power
                .map(|hook| (hook.priority, hook.run))
        },
    ));
    for holder in holders.anyone() {
        found.extend(event_runner::on_pokemon(
            battle,
            holder,
            Handler::AnyBasePower,
            |hooks| hooks.any_base_power.map(|hook| (hook.priority, hook.run)),
        ));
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
        let so_far = PowerSoFar { base, modifier };
        if let Some(by) = (handler.hook)(battle, handler.holder, hit, so_far)? {
            modifier = modifier.chain(by);
            effects.push(handler.effect);
        }
        Ok(ControlFlow::Continue(()))
    })?;
    let power = modifier.apply(base);
    steps.push(changed("base-power", base, power, modifier, effects));
    Ok(power)
}

/// The power an attack starts from, before effects change it: its data's, or what its
/// own code works out, as Triple Axel's grows with each hit (Showdown's
/// `basePowerCallback`). Showdown asks it before the critical hit is rolled, and makes
/// it at least 1 (`clampIntRange`).
///
/// # Errors
///
/// If the move's code needs something that isn't ported, or works out a power of 0:
/// Showdown then deals no damage and goes on with the move, which nothing ported does.
pub(super) fn starting_power(battle: &mut Battle<'_>, hit: &Hit<'_>) -> Result<u32, StepError> {
    let power = match hit.usable.attack.and_then(|hooks| hooks.power) {
        Some(power) => power(battle, hit)?,
        None => hit.usable.data.base_power,
    };
    // No Champions battle reaches this. Of the `basePowerCallback`s of Champions' moves,
    // the ones with a floor give at least 1 (Gyro Ball's `+ 1`, Crush Grip's and Hard
    // Press's `|| 1`, a table's or weight's lowest entry, Beat Up's `5 +`), Eruption's,
    // Water Spout's and Dragon Energy's share is above 0 for a user with HP left and is
    // clamped to 1, and Spit Up's `false` with nothing stored never comes, as its `onTry`
    // fails first.
    if power == 0 {
        return Err(StepError::Unported(Cow::Borrowed(
            "an attack whose own code works out a power of 0",
        )));
    }
    Ok(power)
}
