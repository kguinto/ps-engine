//! Dragon Energy, Eruption and Water Spout: their power is 150 times the share of HP
//! their user has left, rounded down, as Showdown's `basePowerCallback` works it out.
//! `damage/base_power.rs` then makes it at least 1, as Showdown does before the
//! `BasePower` event, so a user at 1 HP has a power of 1, which Misty Terrain halves to
//! 0: no damage.

use super::AttackHooks;

pub(super) const HOOKS: AttackHooks = AttackHooks {
    power: Some(|battle, hit| {
        let user = battle.state.pokemon(hit.user);
        // Showdown divides as a float and floors it later; with whole numbers this
        // small, that's the same as dividing whole numbers.
        Ok(hit.usable.data.base_power * u32::from(user.hp()) / u32::from(user.stats().hp).max(1))
    }),
    ..AttackHooks::NONE
};
