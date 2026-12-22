//! Helping Hand: makes an ally's move this turn stronger.
//!
//! It fails unless the ally has yet to move this turn, or came in this turn. It starts a
//! condition on the ally that lasts until the end of the turn, which says so each time
//! it's started, and again if it's used on the same ally twice. What the condition does
//! to the ally's move waits for attacks; a battle stops before one is used.

use super::MoveHooks;
use crate::trace::HolderId;
use crate::{Arg, EffectName, LineKind, Remaining, Tag};

/// Showdown's name for the condition, which is the move's.
fn condition() -> EffectName {
    EffectName::new("helpinghand").expect("Helping Hand is an effect")
}

pub(super) const HOOKS: MoveHooks = MoveHooks {
    // Nothing can come in partway through a turn yet, so only moving counts.
    try_hit: Some(|battle, _, target| battle.will_move(target)),
    hit: |battle, user, target| {
        // The condition lasts for this turn, and ends at its end.
        if !battle
            .state
            .pokemon(target)
            .volatiles()
            .contains_key(&condition())
        {
            battle.set_condition(HolderId::Pokemon(target), condition(), Remaining::Turns(1));
        }
        let args = vec![
            Arg::Pokemon(battle.pokemon_ref(target)),
            Arg::Effect(crate::Effect::Move(
                crate::MoveId::new("helpinghand").expect("Helping Hand is a move"),
            )),
            Arg::Tag(
                Tag::Of,
                Some(Box::new(Arg::Pokemon(battle.pokemon_ref(user)))),
            ),
        ];
        battle.add(LineKind::SingleTurn, args);
        Ok(true)
    },
};
