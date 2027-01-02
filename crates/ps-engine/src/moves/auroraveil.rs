//! Aurora Veil: in snow, for 5 turns, this one included, or 8 if its user holds Light
//! Clay, physical and special attacks on its user's side are weaker.
//!
//! Its `onTry` fails it unless the weather in effect is snow (Showdown also allows hail,
//! which Champions doesn't have): `-fail|p1a: Ninetales`, with the move marked
//! `[still]`. Otherwise it's a condition on the side, which fails if the side already
//! has it, and says `-sidestart|p1: Red|move: Aurora Veil`. It weakens attacks as Reflect
//! and Light Screen do, but not one that the side's Reflect or Light Screen weakens
//! already (`damage/screens.rs`), and a move that gets through, as its user's
//! Infiltrator makes it, isn't weakened. It counts down in step 26 of the end of the
//! turn, with its sub-order 10, and says so when it ends. Brick Break and the moves like
//! it break it (`moves/brickbreak.rs`), as does Screen Cleaner.

use super::MoveHooks;
use crate::Visibility;
use crate::conditions::{AuroraVeil, ConditionHooks, ConditionResidual, SideCondition, Weather};
use crate::damage::screens;
use crate::effects::{Hooks, ModifyDamage};
use crate::moves::HitOutcome;
use crate::status_guards::Refusal;

/// What the condition does to attacks on its side: one of the final modifiers to
/// damage, at priority 0, as Showdown's `onAnyModifyDamage` (`damage/screens.rs`).
pub(crate) const EVENTS: Hooks = Hooks {
    any_modify_damage: Some(ModifyDamage {
        priority: 0,
        run: |battle, holder, hit, landed| Ok(screens::veil(battle, holder, hit, landed)),
    }),
    ..Hooks::NONE
};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: Some(|battle, _| {
        (!battle.weather_in_effect(Weather::Snowscape)).then_some(Refusal::Loud)
    }),
    try_hit: None,
    hit: |battle, user, _| {
        let turns = super::side_condition::screen_turns(battle, user);
        let veil = SideCondition::AuroraVeil(AuroraVeil {});
        Ok(HitOutcome::from(battle.start_side_condition_saying(
            user.side,
            veil,
            Some(turns),
        )))
    },
};

/// What the condition does beyond weakening attacks.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: Some(ConditionResidual {
        order: Some(26),
        sub_order: 10,
        run: None,
        unported: None,
    }),
    end: Some(super::side_condition::end),
    no_copy: false,
    visibility: Visibility::Log,
};
