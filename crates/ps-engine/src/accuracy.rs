//! A move's chance to hit a target, as Showdown's `hitStepAccuracy` works it out
//! before rolling it (`hit_steps.rs`).
//!
//! A move's own code can change its accuracy first, as Thunder's does in rain and sun.
//! Then the `ModifyAccuracy` event: the target's effects' `onModifyAccuracy`, the
//! user's `onSourceModifyAccuracy`, and the field's, as Gravity's, each a multiplier,
//! chained in the event runner's order (`event_runner.rs`) and applied once. Then stat
//! stages, as everyone's effects make of them (`modify_boost.rs`), as Unaware ignores
//! them, which a move ignores for evasion when its data or an `onModifyMove` handler
//! says so, as Keen Eye's does (`Usable::ignores_evasion`). A one-hit knockout move skips all of these.
//! Last, the `Accuracy` event: the target's `onAccuracy`, as Minimize's and Glaive Rush's
//! conditions', every active Pokémon's `onAnyAccuracy`, as No Guard's, and the user's
//! `onSourceAccuracy`, as Lock-On's condition's, which can make the move sure to hit, with
//! no roll. Toxic used by a Poison type skips it, sure to hit, as Showdown's
//! own code says. Moves that check their accuracy again for each hit run both events too
//! (`multiaccuracy.rs`).
//!
//! Each event's ties are rolled, named after the hit as the accuracy roll is, such as
//! `t3:p1a:rockslide:p2b:accuracy-order` for `ModifyAccuracy` and
//! `t3:p1a:rockslide:p2b:accuracy-check-order` for `Accuracy`. Showdown runs both events
//! for a move that can't miss as well, but nothing ported changes such a move there, so
//! the engine doesn't run them for one.

use std::cmp::Ordering;
use std::ops::ControlFlow;

use ps_data::{Accuracy, Ohko};

use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::effects::Hooks;
use crate::event_runner;
use crate::modify_boost::{self, Active};
use crate::moves::Usable;
use crate::trace::Bearer;
use crate::{
    BoostStat, Handler, MoveId, MoveTarget, PokemonId, Question, RollId, StepError, TypeName,
};

/// How an effect answers as a move has its accuracy checked, and its priority: higher
/// goes first. Showdown's `onAnyAccuracy` and `onSourceAccuracy`.
#[derive(Clone, Copy)]
pub(crate) struct AccuracyCheck {
    /// Showdown's `onAnyAccuracyPriority` or `onSourceAccuracyPriority`.
    pub priority: i8,
    /// Whether it makes the move sure to hit, given its holder, the move's user, its
    /// target and the move.
    pub run: fn(&Battle<'_>, Bearer, PokemonId, PokemonId, MoveId) -> Result<bool, StepError>,
}

/// A move's chance to hit out of 100, or `None` if it can't miss, as Showdown's
/// `hitStepAccuracy`. `name` names the accuracy roll, after which the events' ties are
/// named.
///
/// # Errors
///
/// If a handler returns one, or a tie between handlers can't be rolled.
pub(crate) fn accuracy(
    battle: &mut Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    target: PokemonId,
    name: RollId,
) -> Result<Option<u32>, StepError> {
    // A move's own code can change its accuracy first, as Thunder's in rain.
    let changed = usable
        .attack
        .and_then(|hooks| hooks.accuracy)
        .and_then(|accuracy| accuracy(battle, user, target));
    let Accuracy::Percent(accuracy) = changed.unwrap_or(usable.data.accuracy) else {
        return Ok(None);
    };
    if usable.data.target == MoveTarget::Self_ {
        return Ok(None);
    }
    let accuracy = if let Some(ohko) = usable.data.ohko {
        // A one-hit knockout move hits 30 times in 100, or Sheer Cold 20 for a user that
        // isn't an Ice type, whatever changes accuracy.
        let ice_user = battle.state.pokemon(user).types().contains(&TypeName::Ice);
        if ohko == Ohko::Ice && !ice_user {
            20
        } else {
            30
        }
    } else {
        let modifier = modified(battle, usable, user, target, name)?;
        staged(
            battle,
            usable,
            user,
            target,
            modifier.apply(u32::from(accuracy)),
        )
    };
    // Toxic by a Poison type: Showdown's own code skips the `Accuracy` event for it from
    // generation 8 on, which Champions is past.
    if usable.id.as_str() == "toxic"
        && battle
            .state
            .pokemon(user)
            .types()
            .contains(&TypeName::Poison)
    {
        return Ok(None);
    }
    if sure_to_hit(battle, usable.id, user, target, name)? {
        return Ok(None);
    }
    Ok(Some(accuracy))
}

/// An accuracy changed by the user's accuracy stage and the target's evasion stage, as
/// everyone's effects make of them (`modify_boost.rs`), as Unaware sets them to 0, added
/// together, from -6 to 6: Showdown's `accuracy * (3 + stage) / 3` raised and
/// `accuracy * 3 / (3 + stage)` lowered, rounded down.
fn staged(
    battle: &Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    target: PokemonId,
    accuracy: u32,
) -> u32 {
    let active = Active { user, target };
    let own = |pokemon| *battle.state.pokemon(pokemon).boosts();
    let mut net =
        i32::from(modify_boost::modified(battle, user, own(user), active).get(BoostStat::Accuracy));
    if !usable.ignores_evasion {
        net -= i32::from(
            modify_boost::modified(battle, target, own(target), active).get(BoostStat::Evasion),
        );
    }
    let net = net.clamp(-6, 6);
    let stage = net.unsigned_abs();
    match net.cmp(&0) {
        Ordering::Greater => accuracy * (3 + stage) / 3,
        Ordering::Less => accuracy * 3 / (3 + stage),
        Ordering::Equal => accuracy,
    }
}

/// What the target's and the user's effects and the field's make of a move's accuracy
/// together, as Showdown's `ModifyAccuracy` event: each multiplier chained in the event
/// runner's order, each chain rounded, so the order can matter. `name` names the
/// accuracy roll; the event's ties are rolled as `accuracy-order` after the same hit.
///
/// # Errors
///
/// If a handler returns one, or a tie between handlers can't be rolled.
pub(crate) fn modified(
    battle: &mut Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    target: PokemonId,
    name: RollId,
) -> Result<Modifier, StepError> {
    let on_target = |hooks: &Hooks| hooks.modify_accuracy.map(|hook| (hook.priority, hook.run));
    let mut found = event_runner::on_pokemon(battle, target, Handler::ModifyAccuracy, on_target);
    found.extend(event_runner::on_pokemon(
        battle,
        user,
        Handler::SourceModifyAccuracy,
        |hooks| {
            hooks
                .source_modify_accuracy
                .map(|hook| (hook.priority, hook.run))
        },
    ));
    // Showdown would also find anyone's `onAnyModifyAccuracy`, as Victory Star has, and
    // the target's side's conditions' `onModifyAccuracy`, but nothing ported has either.
    found.extend(event_runner::on_field(
        &battle.state,
        Handler::ModifyAccuracy,
        on_target,
    ));
    let mut modifier = Modifier::ONE;
    let name = RollId {
        question: Question::AccuracyOrder,
        ..name
    };
    battle.run_event(name, found, |battle, handler| {
        if let Some(by) = (handler.hook)(battle, handler.holder, usable, target)? {
            modifier = modifier.chain(by);
        }
        Ok(ControlFlow::Continue(()))
    })?;
    Ok(modifier)
}

/// Whether an effect makes a move sure to hit, as Showdown's `Accuracy` event: the
/// target's `onAccuracy`, as Minimize's condition's, the `onAnyAccuracy` of everyone
/// on the field with HP left, as No Guard's (`event_holders.rs`), then the user's `onSourceAccuracy`, as Lock-On's
/// condition's. `name` names the accuracy roll; the event's ties are rolled
/// as `accuracy-check-order` after the same hit.
///
/// # Errors
///
/// If a handler returns one, or a tie between handlers can't be rolled.
pub(crate) fn sure_to_hit(
    battle: &mut Battle<'_>,
    id: MoveId,
    user: PokemonId,
    target: PokemonId,
    name: RollId,
) -> Result<bool, StepError> {
    let holders = battle.event_holders(target, Some(user));
    let mut found = Vec::new();
    if holders.own {
        found = event_runner::on_pokemon(battle, target, Handler::Accuracy, |hooks| {
            hooks.accuracy.map(|hook| (hook.priority, hook.run))
        });
    }
    for holder in holders.anyone() {
        found.extend(event_runner::on_pokemon(
            battle,
            holder,
            Handler::AnyAccuracy,
            |hooks| hooks.any_accuracy.map(|hook| (hook.priority, hook.run)),
        ));
    }
    found.extend(event_runner::on_pokemon(
        battle,
        user,
        Handler::SourceAccuracy,
        |hooks| hooks.source_accuracy.map(|hook| (hook.priority, hook.run)),
    ));
    // Showdown would also find the target's side's and the field's, but nothing ported
    // has them.
    let mut sure = false;
    let name = RollId {
        question: Question::AccuracyCheckOrder,
        ..name
    };
    // Every handler runs, as Showdown's do once one has made the move sure to hit.
    battle.run_event(name, found, |battle, handler| {
        sure |= (handler.hook)(battle, handler.holder, user, target, id)?;
        Ok(ControlFlow::Continue(()))
    })?;
    Ok(sure)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event_runner::Place;

    #[test]
    fn gravity_chains_before_effects_at_negative_priority() {
        // Gravity is on the field, with a Speed of 0 and sub-order 5, so at priority 0 it
        // comes before Compound Eyes at -1 and Wide Lens at -2, though after any
        // Pokémon's effect at 0.
        let place = |priority, speed, sub_order| Place {
            order: None,
            priority,
            speed,
            sub_order,
            start: 0,
        };
        let gravity = place(0, 0, 5);
        assert!(gravity < place(-1, 100, 7));
        assert!(place(0, 1, 8) < gravity);
        // Chained in that order, Showdown's result is 9780; Gravity last would give 9781.
        let chained = Modifier::ONE
            .chain(Modifier::of(6840))
            .chain(Modifier::of(5325))
            .chain(Modifier::of(4505));
        assert_eq!(chained, Modifier::of(9780));
        let last = Modifier::of(5325)
            .chain(Modifier::of(4505))
            .chain(Modifier::of(6840));
        assert_eq!(last, Modifier::of(9781));
    }
}
