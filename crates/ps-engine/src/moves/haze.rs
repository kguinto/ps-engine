//! Haze: every Pokémon on the field loses its stat changes.
//!
//! It's aimed at the whole field, and its code is the field's `onHitField`: it says
//! `-clearallboost` once, then sets every stat of every Pokémon on the field back to 0,
//! in the order of the field, with no line for each. Nothing can stop the reset, as
//! Showdown's `clearBoosts` runs no event, and the move never fails.

use super::MoveHooks;
use crate::LineKind;
use crate::boosts::Boosts;
use crate::moves::HitOutcome;

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, _, _| {
        battle.add(LineKind::ClearAllBoost, Vec::new());
        for (_, pokemon) in battle.state.active() {
            for stat in Boosts::STATS {
                battle.set_boost(pokemon, stat, 0);
            }
        }
        Ok(HitOutcome::Did)
    },
};
