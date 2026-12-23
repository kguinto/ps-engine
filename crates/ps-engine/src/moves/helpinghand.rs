//! Helping Hand: makes an ally's move this turn stronger.
//!
//! It fails unless the ally has yet to move this turn, or came in this turn. It starts a
//! condition on the ally that lasts until the end of the turn, which says so each time
//! it's started, and again if it's used on the same ally twice. The condition makes
//! the ally's attack half as strong again (`damage.rs`).

use super::MoveHooks;
use crate::conditions::{ConditionHooks, HelpingHand, Volatile};
use crate::{Arg, LineKind, Tag};

/// What the condition does beyond strengthening a move: it lasts until the end of the
/// turn, and ends saying nothing.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: None,
    end: None,
    no_copy: false,
    drag_out: None,
};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    // Nothing can come in partway through a turn yet, so only moving counts.
    try_hit: Some(|battle, _, target| battle.will_move(target)),
    hit: |battle, user, target| {
        // The condition lasts for this turn, and ends at its end.
        let helped = battle.state.pokemon(target).volatiles();
        if helped.get::<HelpingHand>().is_none() {
            battle.start_volatile(target, Volatile::HelpingHand(HelpingHand {}), Some(1));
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
