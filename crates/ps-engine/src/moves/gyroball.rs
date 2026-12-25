//! Gyro Ball: the slower its user is than its target, the stronger it is: 25 times the
//! target's Speed over its user's, rounded down, plus 1, and at most 150, as its
//! `basePowerCallback` works out.
//!
//! Each Speed is worked out as Showdown's `getStat` does, with its stage and what
//! effects make of it (`speed.rs`), and not made negative by Trick Room.

use super::AttackHooks;
use crate::speed::speed;

pub(super) const HOOKS: AttackHooks = AttackHooks {
    power: Some(|battle, hit| {
        let target = speed(battle, hit.target)?;
        let user = speed(battle, hit.user)?;
        // Showdown's division by a Speed of 0 gives infinity, which it makes 1.
        Ok(if user == 0 {
            1
        } else {
            (25 * target / user + 1).min(150)
        })
    }),
    ..AttackHooks::NONE
};
