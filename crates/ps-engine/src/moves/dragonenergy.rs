//! Dragon Energy, Eruption and Water Spout: their power is 150 times the share of HP
//! their user has left, rounded down, and at least 1, as Showdown's `basePowerCallback`
//! works it out and `clampIntRange` makes it before the `BasePower` event. So a user at
//! 1 HP has a power of 1, which Misty Terrain halves to 0: no damage.

use super::AttackHooks;

pub(super) const HOOKS: AttackHooks = AttackHooks {
    power: Some(|battle, hit| {
        let user = battle.state.pokemon(hit.user);
        // Showdown divides as a float and floors it later; with whole numbers this
        // small, that's the same as dividing whole numbers. A share below 1 isn't 0 to
        // Showdown, so it doesn't stop the damage, and the floor and clamp make it 1.
        Ok(
            (hit.usable.data.base_power * u32::from(user.hp()) / u32::from(user.stats().hp).max(1))
                .max(1),
        )
    }),
    ..AttackHooks::NONE
};
