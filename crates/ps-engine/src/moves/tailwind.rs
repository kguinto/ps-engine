//! Tailwind: doubles the Speed of its user's side for 4 turns, this one included.
//!
//! It's a condition on the side (`speed.rs` doubles Speed under it). It fails if the side
//! already has it. It counts down in step 26 of the end of the turn, with its sub-order
//! 5, and says so when it ends.

use super::MoveHooks;
use crate::battle::Battle;
use crate::conditions::{
    ConditionHooks, ConditionKind, ConditionResidual, SideCondition, Tailwind,
};
use crate::trace::Holding;
use crate::{Arg, Effect, LineKind};

/// How many turns it lasts.
const TURNS: u8 = 4;

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_hit: None,
    hit: |battle, user, _| {
        if battle
            .state
            .side(user.side)
            .conditions()
            .get::<Tailwind>()
            .is_some()
        {
            return Ok(false);
        }
        let condition = SideCondition::Tailwind(Tailwind {});
        let effect = condition.effect();
        battle.start_side_condition(user.side, condition, Some(TURNS));
        let args = vec![Arg::Side(user.side), Arg::Effect(effect)];
        battle.add(LineKind::SideStart, args);
        Ok(true)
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
    no_copy: false,
    drag_out: None,
};

fn end(battle: &mut Battle<'_>, on: Holding, effect: Effect) {
    if let Holding::Side(side) = on {
        battle.add(
            LineKind::SideEnd,
            vec![Arg::Side(side), Arg::Effect(effect)],
        );
    }
}
