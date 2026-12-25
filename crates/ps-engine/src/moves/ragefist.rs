//! Rage Fist: 50 more power for each time attacks have hit its user since it came in, up
//! to 350, as its `basePowerCallback` works out from Showdown's `timesAttacked`
//! (`attack.rs`), which Champions clears as its user leaves the field.

use super::AttackHooks;

pub(super) const HOOKS: AttackHooks = AttackHooks {
    power: Some(|battle, hit| {
        let times = battle.state.pokemon(hit.user).times_attacked();
        Ok((50 + 50 * u32::from(times)).min(350))
    }),
    ..AttackHooks::NONE
};
