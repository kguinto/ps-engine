//! Spirit Shackle: an attack whose side effect stops its target switching out while its
//! user is on the field.
//!
//! The side effect is certain to come up but still rolled
//! (`t1:p1a:spiritshackle:p2a:effect`, `side_effects.rs`), so Sheer Force removes it,
//! Shield Dust keeps it off its holder, and a substitute takes the hit instead. It traps
//! the target as Mean Look does, linked to the user (`conditions/trapped.rs`), saying
//! `-activate|p2a: Snorlax|trapped`, unless the target is a Ghost type, which can't be
//! trapped, is trapped that way already, or has fainted.

use super::AttackHooks;
use crate::conditions::trapped;
use crate::trap_pokemon::can_be_trapped;

pub(super) const HOOKS: AttackHooks = AttackHooks {
    side_effect: Some(|battle, hit| {
        // Showdown also asks that its user is on the field, which it is while it attacks.
        if can_be_trapped(battle, hit.target) {
            trapped::start(battle, hit.target, hit.user);
        }
        Ok(())
    }),
    ..AttackHooks::NONE
};
