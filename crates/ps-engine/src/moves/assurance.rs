//! Assurance: twice as strong against a target that has lost HP this turn, as its
//! `basePowerCallback` works out from Showdown's `hurtThisTurn` (`turn_history.rs`).
//!
//! Any loss of HP counts, as from an ally's attack or recoil, but not a move's own cost,
//! such as Substitute's, which Showdown takes without `spreadDamage`. Showdown asks
//! whether the HP it was left with is truthy, so a loss that left it with none wouldn't
//! count, but such a target has fainted and can't be aimed at.

use super::AttackHooks;

pub(super) const HOOKS: AttackHooks = AttackHooks {
    power: Some(|battle, hit| {
        let base = hit.usable.data.base_power;
        let hurt = battle.state.pokemon(hit.target).turn_history().hurt;
        Ok(if hurt.is_some_and(|hp| hp > 0) {
            base * 2
        } else {
            base
        })
    }),
    ..AttackHooks::NONE
};
