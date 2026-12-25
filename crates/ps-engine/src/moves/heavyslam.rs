//! Heavy Slam and Heat Crash: the heavier their user is than their target, the stronger
//! they are, as their `basePowerCallback` works out from both weights (`weight.rs`),
//! the target's first: 40 power for a user less than twice as heavy, then 60 from twice,
//! 80 from three times, 100 from four times and 120 from five times. Showdown has them
//! fail against a Dynamaxed target, which can't happen in Champions; its double damage
//! against a target that used Minimize waits for Minimize, which isn't ported.

use super::AttackHooks;
use crate::weight::weight;

pub(super) const HOOKS: AttackHooks = AttackHooks {
    power: Some(|battle, hit| {
        let target = weight(battle, hit.target)?;
        let user = weight(battle, hit.user)?;
        // The least multiple of the target's weight for each power, highest first.
        let bands = [(5, 120), (4, 100), (3, 80), (2, 60)];
        Ok(bands
            .into_iter()
            .find(|&(times, _)| user >= target * times)
            .map_or(40, |(_, power)| power))
    }),
    ..AttackHooks::NONE
};
