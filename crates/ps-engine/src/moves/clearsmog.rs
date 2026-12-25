//! Clear Smog: an attack that sets all its target's stat stages back to 0.
//!
//! Its `onHit`, once it has done its damage, resets every stage of the target and says
//! `-clearboost|p2a: Snorlax`, even when none was changed, as Showdown's `clearBoosts`
//! runs no event and nothing can stop it. A target behind a substitute isn't reached.

use super::AttackHooks;
use crate::LineKind;
use crate::boosts::Boosts;

pub(super) const HOOKS: AttackHooks = AttackHooks {
    hit: Some(|battle, _, target| {
        for stat in Boosts::STATS {
            battle.set_boost(target, stat, 0);
        }
        let args = vec![battle.pokemon_arg(target)];
        battle.add(LineKind::ClearBoost, args);
        Ok(())
    }),
    ..AttackHooks::NONE
};
