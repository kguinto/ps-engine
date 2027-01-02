//! Skill Swap: its user and its target swap abilities (`ability_change.rs`).
//!
//! It fails, `-fail` with `[still]`, if either has fainted or either ability can't be
//! swapped (`failskillswap`). It gets past a substitute, as its data says.

use super::MoveHooks;
use crate::moves::HitOutcome;

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, target| battle.skill_swap(user, target).map(HitOutcome::from),
};
