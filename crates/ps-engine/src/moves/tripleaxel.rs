//! Triple Axel: hits three times, with 20 more power each time: 20, 40, then 60.
//!
//! Its accuracy is checked before each hit after the first, and it stops at a miss
//! (`attack.rs`, `hit_steps.rs`), as any move with `multiaccuracy` does. Its own code is
//! only its power (`basePowerCallback`).

use super::AttackHooks;

pub(super) const HOOKS: AttackHooks = AttackHooks {
    power: Some(|_, hit| 20 * u32::from(hit.moment.hit.unwrap_or(1))),
    ..AttackHooks::NONE
};
