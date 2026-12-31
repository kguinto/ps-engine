//! Who a move can be aimed at when its user chooses it: the kind of target its data
//! gives, Curse's that depends on its user's types, whether a target has to be chosen
//! in doubles, and which positions a choice can name. A request can show a move aimed
//! differently from how it's used: Pollen Puff only at a foe while its user has Heal
//! Block, which the choice is checked against, though the move is still aimed as its
//! data says once used, as Showdown's `getMoves` changes only the request.

use crate::conditions::HealBlock;
use crate::{MoveId, MoveTarget, Pokemon, Position, TypeName};

/// Who a move can be aimed at as its user's request shows it, which a choice is checked
/// against: as [`target_type`], but Pollen Puff is aimed only at a foe while its user
/// has Heal Block.
pub(crate) fn offered_target_type(
    battle_patch: &ps_data::Patch,
    pokemon: &Pokemon,
    id: MoveId,
) -> MoveTarget {
    if id.as_str() == "pollenpuff" && pokemon.volatiles().get::<HealBlock>().is_some() {
        return MoveTarget::AdjacentFoe;
    }
    target_type(battle_patch, pokemon, id)
}

/// Who a move is aimed at when its user chooses it. Curse is a different move for
/// Ghost types, aimed at a foe, and in Champions at the user for anyone else.
pub(crate) fn target_type(
    battle_patch: &ps_data::Patch,
    pokemon: &Pokemon,
    id: MoveId,
) -> MoveTarget {
    if id.as_str() == "curse" && !pokemon.types().contains(&TypeName::Ghost) {
        return MoveTarget::Self_;
    }
    battle_patch.moves[id.as_str()].target
}

/// Whether a move aimed this way needs its target chosen in doubles, as Showdown's
/// `targetTypeChoices`.
pub(crate) const fn needs_target(target: MoveTarget) -> bool {
    matches!(
        target,
        MoveTarget::Normal
            | MoveTarget::Any
            | MoveTarget::AdjacentAlly
            | MoveTarget::AdjacentAllyOrSelf
            | MoveTarget::AdjacentFoe
    )
}

/// Whether a user can aim a move this way at a position, as Showdown's `validTargetLoc`
/// in doubles and singles, where every position is next to every other. The position has
/// to be one the battle has.
pub(crate) fn valid_target(kind: MoveTarget, user: Position, target: Position) -> bool {
    let is_self = user == target;
    let is_foe = user.side != target.side;
    match kind {
        MoveTarget::RandomNormal | MoveTarget::Scripted | MoveTarget::Normal | MoveTarget::Any => {
            !is_self
        }
        MoveTarget::AdjacentAlly => !is_self && !is_foe,
        MoveTarget::AdjacentAllyOrSelf => !is_foe,
        MoveTarget::AdjacentFoe => is_foe,
        _ => false,
    }
}
