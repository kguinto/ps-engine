//! The final modifiers to damage: Showdown's `ModifyDamage` event, the last step of
//! `damage.rs` before damage of 0 becomes 1, run by the event runner
//! (`event_runner.rs`).
//!
//! The handlers are the attacker's effects' (`onModifyDamage`, such as Life Orb's and
//! Metronome's condition's), the target's (`onSourceModifyDamage`, such as Solid Rock's
//! or a berry that halves a hit, which is eaten as it's asked), anyone's on the field
//! with HP left (`onAnyModifyDamage`, such as Friend Guard's) and each side's
//! conditions' (`onAnyModifyDamage`, the screens', such as Reflect's, `screens.rs`),
//! as `event_holders.rs` says. A tie between
//! them is settled by the hit's `damage-order` roll. Each multiplier is chained, and
//! `damage.rs` applies the result once.

use std::ops::ControlFlow;

use super::{Hit, Landed};
use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::event_runner::{self, Found};
use crate::{Effect, Handler, Question, SideId, StepError};

/// What the final modifiers make together, and the effects that changed the damage.
///
/// # Errors
///
/// If a handler returns one, or a tie between handlers can't be rolled.
pub(super) fn final_modifier(
    battle: &mut Battle<'_>,
    hit: &Hit<'_>,
    landed: Landed,
) -> Result<(Modifier, Vec<Effect>), StepError> {
    let mut found = Vec::new();
    // The event is on the user, with the target as its source.
    let holders = battle.event_holders(hit.user, Some(hit.target));
    if holders.own {
        found.extend(event_runner::on_pokemon(
            battle,
            hit.user,
            Handler::ModifyDamage,
            |hooks| hooks.modify_damage.map(|hook| (hook.priority, hook.run)),
        ));
    }
    if hit.target != hit.user {
        found.extend(event_runner::on_pokemon(
            battle,
            hit.target,
            Handler::SourceModifyDamage,
            |hooks| {
                let hook = hooks.source_modify_damage;
                hook.map(|hook| (hook.priority, hook.run))
            },
        ));
    }
    for holder in holders.anyone() {
        found.extend(event_runner::on_pokemon(
            battle,
            holder,
            Handler::AnyModifyDamage,
            |hooks| {
                hooks
                    .any_modify_damage
                    .map(|hook| (hook.priority, hook.run))
            },
        ));
    }
    for side in [SideId::P1, SideId::P2].into_iter().filter(|_| holders.own) {
        found.extend(event_runner::on_side(
            &battle.state,
            side,
            Handler::AnyModifyDamage,
            |hooks| {
                hooks
                    .any_modify_damage
                    .map(|hook| (hook.priority, hook.run))
            },
        ));
    }
    let mut modifier = Modifier::ONE;
    let mut changed = Vec::new();
    let name = hit.roll(battle, Question::DamageOrder);
    battle.run_event(name, found, |battle, handler: &Found<_>| {
        if let Some(change) = (handler.hook)(battle, handler.holder, hit, landed)? {
            modifier = modifier.chain(change);
            changed.push(handler.effect);
        }
        Ok(ControlFlow::Continue(()))
    })?;
    Ok((modifier, changed))
}
