//! Low Kick and Grass Knot: the heavier their target, the stronger they are, as their
//! `basePowerCallback` works out from its weight (`weight.rs`): 20 power under 10 kg,
//! then 40 from 10 kg, 60 from 25 kg, 80 from 50 kg, 100 from 100 kg and 120 from
//! 200 kg. Showdown has them fail against a Dynamaxed target, which can't happen in
//! Champions.

use super::AttackHooks;
use crate::weight::weight;

pub(super) const HOOKS: AttackHooks = AttackHooks {
    power: Some(|battle, hit| {
        let target = weight(battle, hit.target)?;
        // The least weight, in hectograms, for each power, heaviest first.
        let bands = [(2000, 120), (1000, 100), (500, 80), (250, 60), (100, 40)];
        Ok(bands
            .into_iter()
            .find(|&(least, _)| target >= least)
            .map_or(20, |(_, power)| power))
    }),
    ..AttackHooks::NONE
};
