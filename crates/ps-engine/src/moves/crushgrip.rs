//! Crush Grip and Hard Press: the more of its HP their target has left, the stronger
//! they are, up to 120 and 100 power, and at least 1, as their `basePowerCallback`
//! works out.

use super::AttackHooks;
use crate::battle::Battle;
use crate::damage::Hit;

pub(super) const CRUSH_GRIP: AttackHooks = AttackHooks {
    power: Some(|battle, hit| Ok(power(battle, hit, 120))),
    ..AttackHooks::NONE
};

pub(super) const HARD_PRESS: AttackHooks = AttackHooks {
    power: Some(|battle, hit| Ok(power(battle, hit, 100))),
    ..AttackHooks::NONE
};

/// The power, of at most `most`, for the target's share of HP left. Showdown takes the
/// share in 4096ths, rounded down, then rounds the power half down to a hundredth, and
/// down again to a whole number.
fn power(battle: &Battle<'_>, hit: &Hit<'_>, most: u32) -> u32 {
    let target = battle.state.pokemon(hit.target);
    let share = u32::from(target.hp()) * 4096 / u32::from(target.stats().hp).max(1);
    ((most * (100 * share) + 2047) / 4096 / 100).max(1)
}
