//! Tailwind: doubles the Speed of its user's side for 4 turns, this one included.
//!
//! It's a condition on the side (`speed.rs` doubles Speed under it). It fails if the side
//! already has it (`side_condition.rs`). It counts down in step 26 of the end of the
//! turn, with its sub-order 5, and says so when it ends.

use super::MoveHooks;
use crate::Visibility;
use crate::conditions::{ConditionHooks, ConditionResidual, SideCondition, Tailwind};

/// How many turns it lasts.
const TURNS: u8 = 4;

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| {
        let tailwind = SideCondition::Tailwind(Tailwind {});
        Ok(battle.start_side_condition_saying(user.side, tailwind, Some(TURNS)))
    },
};

/// What the condition does.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: Some(ConditionResidual {
        order: Some(26),
        sub_order: 5,
        run: None,
        unported: None,
    }),
    end: Some(super::side_condition::end),
    no_copy: false,
    visibility: Visibility::Log,
    drag_out: None,
};
