//! Tri Attack: a 1 in 5 chance to burn, paralyze or freeze its target.
//!
//! The chance is an ordinary side effect's (`t1:p1a:triattack:p2a:effect`). When it
//! comes up, its code picks one of the three at random (`t1:p1a:triattack:p2a:status`)
//! and tries to give it, as Showdown's `trySetStatus`: nothing is said if the target
//! already has a status or can't have that one (`side_effects.rs`).

use super::AttackHooks;
use crate::StatusId;
use crate::side_effects;

pub(super) const HOOKS: AttackHooks = AttackHooks {
    side_effect: Some(|battle, hit| {
        side_effects::give_random_status(battle, hit, [StatusId::Brn, StatusId::Par, StatusId::Frz])
    }),
    ..AttackHooks::NONE
};
