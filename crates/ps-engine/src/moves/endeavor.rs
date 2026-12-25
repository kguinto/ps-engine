//! Endeavor: cuts its target's HP down to its user's.
//!
//! It affects only a target with more HP than its user (its `onTryImmunity`,
//! `hit_immunity.rs`), and takes the difference (its `damageCallback`), so nothing is
//! rolled for its damage and nothing changes it (`damage.rs`).

use super::AttackHooks;
use crate::effects::Hooks;

pub(super) const HOOKS: AttackHooks = AttackHooks {
    damage: Some(|battle, user, target| {
        let hp = |pokemon| u32::from(battle.state.pokemon(pokemon).hp());
        // Its check that it can affect the target (`EVENTS`) makes sure the target has
        // more.
        hp(target).saturating_sub(hp(user))
    }),
    ..AttackHooks::NONE
};

/// Its check that it can affect a target.
pub(crate) const EVENTS: Hooks = Hooks {
    try_immunity: Some(|battle, target, user| {
        let hp = |pokemon| battle.state.pokemon(pokemon).hp();
        Ok(hp(user) < hp(target))
    }),
    ..Hooks::NONE
};
