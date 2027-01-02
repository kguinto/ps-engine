//! Light Screen: for 5 turns, this one included, or 8 if its user holds Light Clay,
//! special attacks on its user's side are weaker.
//!
//! It's a condition on the side, which fails if the side already has it. While it's
//! there, a special attack on a Pokémon of the side by someone else, other than a
//! critical hit, does about two thirds of its damage in doubles (×2732/4096), or half in
//! singles, as Showdown's `onAnyModifyDamage` (`damage.rs`). It counts down in step 26
//! of the end of the turn, with its sub-order 2, and says so when it ends.

use crate::moves::HitOutcome;
use ps_data::MoveCategory;

use super::MoveHooks;
use crate::Visibility;
use crate::conditions::{ConditionHooks, ConditionResidual, LightScreen, SideCondition};
use crate::damage::screens;
use crate::effects::{Hooks, ModifyDamage};

/// What the condition does to attacks on its side: one of the final modifiers to
/// damage, at priority 0, as Showdown's `onAnyModifyDamage` (`damage/screens.rs`).
pub(crate) const EVENTS: Hooks = Hooks {
    any_modify_damage: Some(ModifyDamage {
        priority: 0,
        run: |battle, holder, hit, landed| {
            Ok(screens::weaken(
                battle,
                holder,
                hit,
                landed,
                MoveCategory::Special,
            ))
        },
    }),
    ..Hooks::NONE
};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| {
        let turns = super::side_condition::screen_turns(battle, user);
        let screen = SideCondition::LightScreen(LightScreen {});
        Ok(HitOutcome::from(battle.start_side_condition_saying(
            user.side,
            screen,
            Some(turns),
        )))
    },
};

/// What the condition does beyond weakening attacks.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: Some(ConditionResidual {
        order: Some(26),
        sub_order: 2,
        run: None,
        unported: None,
    }),
    end: Some(super::side_condition::end),
    no_copy: false,
    visibility: Visibility::Log,
};
