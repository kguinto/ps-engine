//! Electro Ball: the faster its user is than its target, the stronger it is: 40, 60,
//! 80, 120 or 150 power for a user less than twice, twice, three times, four times, or
//! five times or more as fast, as its `basePowerCallback` works out.
//!
//! Each Speed is worked out as Showdown's `getStat` does, with its stage and what
//! effects make of it (`speed.rs`), and not made negative by Trick Room.

use super::AttackHooks;
use crate::speed::speed;

pub(super) const HOOKS: AttackHooks = AttackHooks {
    power: Some(|battle, hit| {
        let user = speed(battle, hit.user)?;
        let target = speed(battle, hit.target)?;
        // Showdown's division by a Speed of 0 gives infinity or NaN, which it makes 0.
        let ratio = user.checked_div(target).unwrap_or(0);
        Ok([40, 60, 80, 120, 150][usize::try_from(ratio.min(4)).expect("at most 4")])
    }),
    ..AttackHooks::NONE
};
