//! Revival Blessing: its user's player picks a Pokémon of theirs that has fainted, which
//! comes back with half its HP.
//!
//! It fails if no Pokémon its side brought has fainted. Otherwise Showdown marks the
//! user's slot and switches the user out in name only, which stops the turn with a
//! switch request for its slot (`self_switch.rs`), the user shown as `reviving`. The
//! choice is read and the Pokémon revived by `revival.rs`.
//!
//! Showdown marks the slot with a condition, `revivalblessing`, as the move hits, and
//! takes it away once the Pokémon is revived. It lasts a turn, and has no handlers.

use super::{MoveHooks, OwnTryHit};
use crate::PokemonId;
use crate::Visibility;
use crate::conditions::{ConditionHooks, ConditionResidual, RevivalBlessing, SlotCondition};
use crate::moves::HitOutcome;

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: Some(OwnTryHit::Check(|battle, user, _| {
        battle.state.side(user.side).lineup().iter().any(|&index| {
            battle.fainted(PokemonId {
                side: user.side,
                index,
            })
        })
    })),
    hit: |battle, user, _| {
        if let Some(position) = battle.state.position(user) {
            let slot = battle.state.side(user.side).slot_conditions(position.slot);
            if slot.get::<RevivalBlessing>().is_none() {
                let condition = SlotCondition::RevivalBlessing(RevivalBlessing {});
                battle.start_slot_condition(position, condition, Some(1));
            }
        }
        battle.revive_later(user);
        Ok(HitOutcome::Did)
    },
};

/// What the condition on the slot does: it only lasts a turn.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: Some(ConditionResidual {
        order: None,
        sub_order: 3,
        run: None,
        unported: None,
    }),
    end: None,
    no_copy: false,
    // It has no line of its own.
    visibility: Visibility::Internal,
};
