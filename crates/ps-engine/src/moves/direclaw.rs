//! Dire Claw: in Champions, a 3 in 10 chance to poison, paralyze or put its target to
//! sleep, where Showdown's other formats have 1 in 2.
//!
//! The chance is an ordinary side effect's (`t1:p1a:direclaw:p2a:effect`). When it comes
//! up, its code picks one of the three at random (`t1:p1a:direclaw:p2a:status`) and tries
//! to give it, as Showdown's `trySetStatus`: nothing is said if the target already has a
//! status or can't have that one (`side_effects.rs`). Unlike Spore's, the sleep it gives
//! doesn't name the move: Showdown names the side effect as its cause, which isn't a
//! move.

use super::AttackHooks;
use crate::StatusId;
use crate::side_effects;

pub(super) const HOOKS: AttackHooks = AttackHooks {
    side_effect: Some(|battle, hit| {
        side_effects::give_random_status(battle, hit, [StatusId::Psn, StatusId::Par, StatusId::Slp])
    }),
    ..AttackHooks::NONE
};
