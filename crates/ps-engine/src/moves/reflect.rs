//! Reflect: for 5 turns, this one included, or 8 if its user holds Light Clay, physical
//! attacks on its user's side are weaker.
//!
//! It works as Light Screen does for special attacks (`moves/lightscreen.rs`), and
//! counts down with its sub-order 1.

use super::MoveHooks;
use crate::battle::Battle;
use crate::conditions::{ConditionHooks, ConditionResidual, Reflect, SideCondition};
use crate::{ItemId, PokemonId};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_hit: None,
    hit: |battle, user, _| {
        let turns = screen_turns(battle, user);
        let screen = SideCondition::Reflect(Reflect {});
        Ok(battle.start_side_condition_saying(user.side, screen, turns))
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
    end: Some(super::tailwind::end),
};

/// How many turns a screen started by this user lasts, as its `durationCallback`: 5, or
/// 8 if it holds Light Clay.
pub(super) fn screen_turns(battle: &Battle<'_>, user: PokemonId) -> u8 {
    let clay = ItemId::new("lightclay").expect("an item");
    if battle.state.pokemon(user).item() == Some(clay) {
        8
    } else {
        5
    }
}
