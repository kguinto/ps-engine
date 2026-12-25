//! Flail and Reversal: the less of its HP their user has left, the stronger they are,
//! from 20 to 200 power, as their `basePowerCallback` works out.

use super::AttackHooks;

pub(super) const HOOKS: AttackHooks = AttackHooks {
    power: Some(|battle, hit| {
        let user = battle.state.pokemon(hit.user);
        // The share of HP left in 48ths, rounded down, and at least 1.
        let ratio = (u32::from(user.hp()) * 48 / u32::from(user.stats().hp).max(1)).max(1);
        Ok(match ratio {
            0..2 => 200,
            2..5 => 150,
            5..10 => 100,
            10..17 => 80,
            17..33 => 40,
            _ => 20,
        })
    }),
    ..AttackHooks::NONE
};
