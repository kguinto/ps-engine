//! Moves aimed their own way (Showdown's `scripted`), as Counter, Mirror Coat,
//! Comeuppance and Metal Burst are, which hit back at whoever last hurt their user.
//!
//! They're chosen with no target. In doubles Showdown aims one at a foe at random when
//! it's chosen, the roll `t1:p1a:counter:target`, and then the move's code may aim it
//! elsewhere (`moves/counter.rs`, `moves/comeuppance.rs`). In singles it's aimed at the
//! foe, with no roll. The engine aims one in doubles only once its user is sure to use
//! it, after the checks that can stop it (`use_move.rs`): the harness names the pick
//! only for a move that's used.

use crate::battle::Battle;
use crate::moves;
use crate::targets::{Aim, drawn, land, random_target};
use crate::{GameType, MoveId, MoveTarget, PokemonId, RollId, StepError};

/// Whether a move is aimed only once its user is sure to use it, after the checks that
/// can stop it: one aimed its own way (`scripted`), in doubles. Showdown picks its foe
/// when it's chosen, and the harness names that pick only if the move is used.
pub(crate) fn aimed_late(battle: &Battle<'_>, user: PokemonId, id: MoveId) -> bool {
    let kind = moves::target_type(battle.patch, battle.state.pokemon(user), id);
    battle.state.game_type() == GameType::Doubles && kind == MoveTarget::Scripted
}

/// Who a move aimed its own way (`scripted`), as Counter and Comeuppance are, is aimed
/// at. It's chosen with no target, so Showdown aims it at a foe picked at random by the
/// roll `name`, in doubles, or at the foe, in singles; then where the move's own code
/// says, as Comeuppance's `onModifyTarget` does; at a foe picked at random again if a
/// foe it's aimed at has fainted; then, in doubles, where its user's condition says, as
/// Counter's `onRedirectTarget` does, or to an ability's holder that draws it.
///
/// Showdown picks the first foe when the move is chosen, and again if that foe has
/// fainted. The engine picks once, when the move is used, from the foes left then, which
/// gives the same result under the same name.
pub(crate) fn aim(
    battle: &mut Battle<'_>,
    user: PokemonId,
    id: MoveId,
    name: RollId,
) -> Result<Aim, StepError> {
    let kind = MoveTarget::Scripted;
    let mut target = random_target(battle, user, kind, name)?;
    if let Some(at) = moves::comeuppance::modify_target(battle, user, id) {
        target = battle.state.at(at);
    }
    if target.is_none_or(|target| target.side != user.side && battle.fainted(target)) {
        target = random_target(battle, user, kind, name)?;
    }
    if battle.state.game_type() == GameType::Doubles
        && let Some(at) = moves::counter::redirect(battle, user, id)
    {
        target = battle.state.at(at);
    }
    let drawn_by = target.and_then(|target| drawn(battle, user, id, kind, target));
    let target = drawn_by.map_or(target, |(holder, _)| Some(holder));
    let mut aim = land(battle, target);
    aim.drawn_by = drawn_by;
    Ok(aim)
}
