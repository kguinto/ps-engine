//! Tailwind: doubles the Speed of its user's side for 4 turns, this one included.
//!
//! It's a condition on the side (`speed.rs` doubles Speed under it). It fails if the side
//! already has it. Starting such a condition from a move, and saying so, is shared with
//! the other side conditions moves start (`start_side_condition_saying`). It counts down in step 26 of the end of the turn, with its sub-order
//! 5, and says so when it ends.

use super::MoveHooks;
use crate::battle::Battle;
use crate::conditions::{
    ConditionHooks, ConditionKind, ConditionResidual, SideCondition, Tailwind,
};
use crate::trace::Holding;
use crate::{Arg, Effect, LineKind, SideId};

/// How many turns it lasts.
const TURNS: u8 = 4;

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_hit: None,
    hit: |battle, user, _| {
        let tailwind = SideCondition::Tailwind(Tailwind {});
        Ok(battle.start_side_condition_saying(user.side, tailwind, TURNS))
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
    end: Some(end),
};

/// Says a condition on a side has ended, as Tailwind and the other side conditions
/// started by moves do.
pub(crate) fn end(battle: &mut Battle<'_>, on: Holding, effect: Effect) {
    if let Holding::Side(side) = on {
        battle.add(
            LineKind::SideEnd,
            vec![Arg::Side(side), Arg::Effect(effect)],
        );
    }
}

impl Battle<'_> {
    /// Starts a condition on a side from a move, for a number of turns, and says so, or
    /// says it couldn't because the side has it already: Showdown's `addSideCondition`
    /// for a condition with no `onSideRestart`.
    pub(crate) fn start_side_condition_saying(
        &mut self,
        side: SideId,
        condition: SideCondition,
        turns: u8,
    ) -> bool {
        if self.state.side(side).conditions().contains(condition.id()) {
            return false;
        }
        let effect = condition.effect();
        self.start_side_condition(side, condition, Some(turns));
        self.add(
            LineKind::SideStart,
            vec![Arg::Side(side), Arg::Effect(effect)],
        );
        true
    }
}
