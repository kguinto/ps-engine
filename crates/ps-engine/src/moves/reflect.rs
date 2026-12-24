//! Reflect: for 5 turns, this one included, or 8 if its user holds Light Clay, physical
//! attacks on its user's side are weaker.
//!
//! It works as Light Screen does for special attacks (`moves/lightscreen.rs`), and
//! counts down with its sub-order 1.

use super::MoveHooks;
use crate::conditions::{ConditionHooks, ConditionResidual, Reflect, SideCondition};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| {
        let turns = super::side_condition::screen_turns(battle, user);
        let screen = SideCondition::Reflect(Reflect {});
        Ok(battle.start_side_condition_saying(user.side, screen, Some(turns)))
    },
};

/// What the condition does beyond weakening attacks.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: Some(ConditionResidual {
        order: Some(26),
        sub_order: 1,
        run: None,
        unported: None,
    }),
    end: Some(super::side_condition::end),
    no_copy: false,
    drag_out: None,
};
