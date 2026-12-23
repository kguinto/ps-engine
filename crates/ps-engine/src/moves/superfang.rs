//! Super Fang: takes half its target's HP, rounded down, and at least 1.
//!
//! Its damage takes the place of the usual calculation, so it rolls neither a critical
//! hit nor damage, and nothing changes it (`damage.rs`). Type immunity and accuracy
//! still apply.

use super::AttackHooks;

pub(super) const HOOKS: AttackHooks = AttackHooks {
    // Showdown's `clampIntRange(hp / 2, 1)`, cut to a whole number when it's dealt.
    damage: Some(|battle, _, target| (u32::from(battle.state.pokemon(target).hp()) / 2).max(1)),
    ..AttackHooks::NONE
};
