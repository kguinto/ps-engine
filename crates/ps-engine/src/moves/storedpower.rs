//! Stored Power and Power Trip: 20 more power for each stage its user's stats are
//! raised, as their `basePowerCallback` works out. Lowered stats don't count against
//! it.

use super::AttackHooks;

pub(super) const HOOKS: AttackHooks = AttackHooks {
    power: Some(|battle, hit| {
        let raised: u32 = battle
            .state
            .pokemon(hit.user)
            .boosts()
            .changed()
            .filter_map(|(_, stage)| u32::try_from(stage).ok())
            .sum();
        Ok(hit.usable.data.base_power + 20 * raised)
    }),
    ..AttackHooks::NONE
};
