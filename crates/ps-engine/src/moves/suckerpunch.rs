//! Sucker Punch and Upper Hand: attacks that work only against a target about to attack,
//! read from its move still to come this turn (`queued_move.rs`).
//!
//! Each one's `onTry` runs once its targets are known (`move_checks.rs`), and fails the
//! move, `-fail|p1a: Absol` and `[still]`, if the target has no move still to come: it
//! has moved already, switched in this turn, or is to recharge, which Showdown chooses
//! as its Recharge move, a status move. Sucker Punch also fails against a status move,
//! other than Me First, which Champions doesn't have. Upper Hand also fails unless the
//! move is an attack with raised priority: the priority Showdown last worked out for it
//! as the moves were sorted, so a move made faster by its user's ability, as Gale Wings
//! does, counts, and the fraction Quick Claw or Quick Draw gives doesn't
//! (`move_priority.rs`). Upper Hand's flinch is in its data.

use ps_data::MoveCategory;

use super::AttackHooks;
use crate::battle::Battle;
use crate::move_priority;
use crate::status_guards::Refusal;
use crate::use_move::Chosen;
use crate::{MoveId, PokemonId};

/// Sucker Punch's hooks: it fails unless its target is about to use a move that isn't a
/// status move.
pub(super) const SUCKER_PUNCH: AttackHooks = AttackHooks {
    try_use_against: Some(|battle, _, target| {
        let works = queued_move(battle, target)
            .is_some_and(|id| !is_status(battle, id) || id.as_str() == "mefirst");
        (!works).then_some(Refusal::Loud)
    }),
    ..AttackHooks::NONE
};

/// Upper Hand's hooks: it fails unless its target is about to use an attack with raised
/// priority.
pub(super) const UPPER_HAND: AttackHooks = AttackHooks {
    try_use_against: Some(|battle, _, target| {
        let works = queued_move(battle, target).is_some_and(|id| {
            !is_status(battle, id) && move_priority::as_used(battle, target, id) > 0
        });
        (!works).then_some(Refusal::Loud)
    }),
    ..AttackHooks::NONE
};

/// The move the target is about to use, if it has one still to come and it isn't to
/// recharge.
fn queued_move(battle: &Battle<'_>, target: PokemonId) -> Option<MoveId> {
    match battle.queued_choice(target)? {
        Chosen::Move(id) => Some(id),
        Chosen::Recharge => None,
    }
}

fn is_status(battle: &Battle<'_>, id: MoveId) -> bool {
    battle.patch.moves[id.as_str()].category == MoveCategory::Status
}
