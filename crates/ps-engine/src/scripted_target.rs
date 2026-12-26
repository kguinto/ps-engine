//! Moves aimed their own way (Showdown's `scripted`), as Counter, Mirror Coat,
//! Comeuppance and Metal Burst are, which hit back at whoever last hurt their user.
//!
//! They're chosen with no target. In doubles Showdown aims one at a foe at random when
//! it's chosen, the roll `t1:p1a:counter:target`, and then the move's code may aim it
//! elsewhere (`moves/counter.rs`, `moves/comeuppance.rs`). In singles it's aimed at the
//! foe, with no roll. The engine aims one in doubles only once its user is sure to use
//! it, after the checks that can stop it (`use_move.rs`): the harness names the pick
//! only for a move that's used.
//!
//! Two events can aim it elsewhere, each answered from the effects' hook tables.
//! `ModifyTarget` is a `runEvent` that Showdown runs with `onEffect`, so the move's own
//! `onModifyTarget`, as Comeuppance's, is sorted with the rest
//! (`event_runner::move_handler`); no other effect in Champions has one, so nothing
//! ties and the event has no roll name. `RedirectTarget` is a `priorityEvent`, asked
//! only in doubles, which takes the first answer without a shuffle
//! (`event_runner::first_answer`): a foe's Follow Me or Rage Powder, whose
//! `onFoeRedirectTarget` has priority 1 (`move_drawing.rs`), then the user's conditions'
//! `onRedirectTarget`, as Counter's, at priority -1. Lightning Rod's and Storm Drain's `onAnyRedirectTarget` belong to the same
//! event in Showdown, but only draw moves of a type none of these moves has, so the
//! engine asks them afterwards, once the move's type is known (`move_drawing.rs`), which
//! comes to the same.

use std::ops::ControlFlow;

use crate::battle::Battle;
use crate::conditions::commanding;
use crate::event_runner;
use crate::move_drawing::{self, Undrawn};
use crate::moves;
use crate::targets::{Aim, land, random_target};
use crate::trace::Bearer;
use crate::{GameType, Handler, MoveId, MoveTarget, PokemonId, Position, RollId, StepError};

/// Where a move's own code aims it instead, given its user, if anywhere: Showdown's
/// `onModifyTarget`.
pub(crate) type ModifyTarget = fn(&Battle<'_>, PokemonId) -> Option<Position>;

/// Where an effect aims its holder's move instead, and its priority: higher goes first.
#[derive(Clone, Copy)]
pub(crate) struct RedirectTarget {
    /// Showdown's `onRedirectTargetPriority`.
    pub priority: i8,
    /// Called with the effect's holder, the move's user and the move: the position to
    /// aim it at, if it answers.
    pub run: fn(&Battle<'_>, Bearer, PokemonId, MoveId) -> Option<Position>,
}

/// Whether a move is aimed only once its user is sure to use it, after the checks that
/// can stop it: one aimed its own way (`scripted`), in doubles. Showdown picks its foe
/// when it's chosen, and the harness names that pick only if the move is used.
pub(crate) fn aimed_late(battle: &Battle<'_>, user: PokemonId, id: MoveId) -> bool {
    let kind = moves::target_type(battle.patch, battle.state.pokemon(user), id);
    battle.state.game_type() == GameType::Doubles && kind == MoveTarget::Scripted
}

/// Who a move aimed its own way (`scripted`), as Counter and Comeuppance are, is aimed
/// at. It's chosen with no target, so Showdown aims it at a foe picked at random by the
/// roll `name`, in doubles, or at the foe, in singles; then where the `ModifyTarget`
/// event says, as Comeuppance's `onModifyTarget` does; at a foe picked at random again
/// if a foe it's aimed at has fainted or is inside its partner's mouth through Commander;
/// then, in doubles, where the `RedirectTarget`
/// event says, as Counter's condition's `onRedirectTarget` does, or to an ability's
/// holder that draws it.
///
/// Showdown picks the first foe when the move is chosen, and again if that foe has
/// fainted. The engine picks once, when the move is used, from the foes left then, which
/// gives the same result under the same name. A move used from inside another, as by
/// Copycat, isn't `chosen`: Showdown picks a foe for it only if `ModifyTarget` doesn't
/// aim it.
pub(crate) fn aim(
    battle: &mut Battle<'_>,
    user: PokemonId,
    id: MoveId,
    name: RollId,
    chosen: bool,
) -> Result<Aim, StepError> {
    let kind = MoveTarget::Scripted;
    let mut target = if chosen {
        random_target(battle, user, kind, name)?
    } else {
        None
    };
    if let Some(at) = modify_target(battle, user, id)? {
        target = battle.state.at(at);
    } else if !chosen {
        target = random_target(battle, user, kind, name)?;
    }
    if target
        .is_none_or(|target| target.side != user.side && commanding::out_of_reach(battle, target))
    {
        target = random_target(battle, user, kind, name)?;
    }
    if let Some(holder) = move_drawing::follower(battle, user, kind)? {
        return Ok(land(battle, Some(holder)));
    }
    if battle.state.game_type() == GameType::Doubles
        && let Some(at) = redirect_target(battle, user, id)
    {
        target = battle.state.at(at);
    }
    let mut aim = land(battle, target);
    aim.undrawn = target.map(|target| Undrawn::at(kind, target));
    Ok(aim)
}

/// Runs the `ModifyTarget` event: where the move's own `onModifyTarget` aims it, if
/// anywhere. Its user holds it.
fn modify_target(
    battle: &mut Battle<'_>,
    user: PokemonId,
    id: MoveId,
) -> Result<Option<Position>, StepError> {
    let Some(own) = moves::events(id).modify_target else {
        return Ok(None);
    };
    let found = vec![event_runner::move_handler(
        &battle.state,
        id,
        user,
        Handler::ModifyTarget,
        0,
        own,
    )];
    let mut aimed = None;
    battle.run_untied_event(found, |battle, handler| {
        aimed = (handler.hook)(battle, user);
        Ok(ControlFlow::Continue(()))
    })?;
    Ok(aimed)
}

/// Asks the `RedirectTarget` event: where the first of its user's effects to answer aims
/// the move, if any does.
fn redirect_target(battle: &Battle<'_>, user: PokemonId, id: MoveId) -> Option<Position> {
    let found = event_runner::on_pokemon(battle, user, Handler::RedirectTarget, |hooks| {
        hooks.redirect_target.map(|hook| (hook.priority, hook.run))
    });
    event_runner::first_answer(found, |handler| {
        (handler.hook)(battle, handler.holder, user, id)
    })
}
