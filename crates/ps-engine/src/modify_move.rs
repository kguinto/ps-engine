//! The `ModifyMove` event: what changes a move as its user uses it, just before its
//! `move` line, as Showdown's `useMoveInner` asks.
//!
//! Showdown asks it twice. First the move's own `onModifyMove`, with `singleEvent`, so
//! it runs alone, before anything else, sorted with nothing and with no tie to settle
//! ([`Battle::run_single_event`]): Struggle's makes it typeless and says so. Then
//! everyone else's, with `runEvent`, which the event runner (`event_runner.rs`) sorts:
//! the user's own effects, its side's conditions and the field's, as Wonder Room's
//! hints at the stat a move such as Body Press attacks with, and Scrappy makes its
//! holder's Normal and Fighting moves ignore the target's types (`hit_immunity.rs`).
//! Each comes from its effect's hook table ([`Hooks::modify_move`]; a move's own is
//! `moves::events`), and may change the move for the rest of its use. Each part comes
//! just after the `ModifyType` part of the same kind (`modify_type.rs`), as Showdown asks
//! them: the move's own `onModifyType`, its own `onModifyMove`, everyone else's
//! `onModifyType`, then everyone else's `onModifyMove`.
//!
//! The event has no roll name. The user's ability and the field's conditions never tie,
//! as their sub-orders differ. Two field conditions answer here, Gravity and Wonder
//! Room, and with both up they tie on every move: same priority, no Speed, sub-order 5,
//! which Showdown shuffles. Their order can't change the battle, so the tie needs no
//! roll: they run in the order found, and neither goes in the trace
//! ([`Battle::run_untied_event_but_for`]). Gravity's handler acts only on a move with
//! the `gravity` flag, and Wonder Room's only on one with `overrideOffensiveStat`, which
//! only Body Press has, and Body Press has no `gravity` flag: so the two never act on
//! the same move, and whichever runs first, the other does nothing. Any other tie here,
//! such as between two of the user's conditions, still stops the battle, naming the
//! event. A handler
//! may stop the move, as Gravity's and Throat Chop's stop a move another move calls
//! (`called_move.rs`), which their `onBeforeMove` would have stopped had it been chosen:
//! the move then ends with no `move` line. Some other effects' `onModifyMove`, which change the move without saying
//! anything, are still worked out where the change matters, as a Choice item's lock
//! (`use_move.rs`), King's Rock's flinch (`side_effects.rs`) and Mold Breaker's
//! (`broken_abilities.rs`); allies' and foes' handlers, which no ported effect has,
//! aren't asked.

use std::ops::ControlFlow;

use crate::battle::Battle;
use crate::conditions::{ConditionKind, PseudoWeather};
use crate::effects::Hooks;
use crate::event_runner;
use crate::modify_type;
use crate::moves::{self, Usable};
use crate::trace::Bearer;
use crate::{Effect, Handler, PokemonId, StepError};

/// What an effect changes of a move its user is about to use, and its priority: higher
/// goes first. A move's own handler runs alone, so its priority doesn't count.
#[derive(Clone, Copy)]
pub(crate) struct ModifyMove {
    /// Showdown's `onModifyMovePriority`.
    pub priority: i8,
    /// Called with the effect's holder, the move's user, its target if it has one, and
    /// the move, which it may change. It says whether the move goes on: one that
    /// doesn't has said why.
    pub run: ModifyMoveRun,
}

/// A [`ModifyMove`] hook's function.
pub(crate) type ModifyMoveRun = fn(
    &mut Battle<'_>,
    Bearer,
    PokemonId,
    Option<PokemonId>,
    &mut Usable,
) -> Result<bool, StepError>;

/// Runs the `ModifyType` and `ModifyMove` events for a move its user is about to use at
/// `target`, if it has one: the move's own handlers, then everyone else's. Says whether
/// the move goes on: everyone else's `ModifyMove` may stop it, having said why, but the
/// move's own can't, as Showdown ignores what its `singleEvent` gives.
///
/// # Errors
///
/// If a handler returns one.
pub(crate) fn run(
    battle: &mut Battle<'_>,
    usable: &mut Usable,
    user: PokemonId,
    target: Option<PokemonId>,
) -> Result<bool, StepError> {
    modify_type::run_own(battle, usable, user)?;
    if let Some(own) = moves::events(usable.id).modify_move {
        let holder = Bearer::Pokemon(user);
        battle.run_single_event(
            Effect::Move(usable.id),
            holder,
            Handler::ModifyMove,
            |battle| (own.run)(battle, holder, user, target, usable).map(|_| ()),
        )?;
    }
    modify_type::run_others(battle, usable, user)?;
    let hook = |hooks: &Hooks| hooks.modify_move.map(|hook| (hook.priority, hook.run));
    let mut found = event_runner::on_pokemon(battle, user, Handler::ModifyMove, hook);
    found.extend(event_runner::on_side(
        &battle.state,
        user.side,
        Handler::ModifyMove,
        hook,
    ));
    found.extend(event_runner::on_field(
        &battle.state,
        Handler::ModifyMove,
        hook,
    ));
    let mut goes_on = true;
    battle.run_untied_event_but_for(found, order_cannot_matter, |battle, handler| {
        if (handler.hook)(battle, handler.holder, user, target, usable)? {
            Ok(ControlFlow::Continue(()))
        } else {
            goes_on = false;
            Ok(ControlFlow::Break(()))
        }
    })?;
    Ok(goes_on)
}

/// Whether a tie between `effects` can run in the order found: only Gravity's and Wonder
/// Room's, which never act on the same move (see the module doc).
fn order_cannot_matter(effects: &[Effect]) -> bool {
    let gravity = PseudoWeather::Gravity.effect();
    let wonder_room = PseudoWeather::WonderRoom.effect();
    matches!(effects, [a, b] if (*a, *b) == (gravity, wonder_room) || (*a, *b) == (wonder_room, gravity))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_gravity_and_wonder_room_may_tie_in_the_order_found() {
        let gravity = PseudoWeather::Gravity.effect();
        let wonder_room = PseudoWeather::WonderRoom.effect();
        let fairy_lock = PseudoWeather::FairyLock.effect();
        assert!(order_cannot_matter(&[gravity, wonder_room]));
        assert!(order_cannot_matter(&[wonder_room, gravity]));
        assert!(!order_cannot_matter(&[gravity, fairy_lock]));
        assert!(!order_cannot_matter(&[gravity, wonder_room, fairy_lock]));
        assert!(!order_cannot_matter(&[gravity, gravity]));
    }
}
