//! Topsy-Turvy: reverses its target's stat stages.
//!
//! Its `onHit` turns each stage that isn't 0 into its opposite, with no line for each
//! and no event, so nothing can stop it, then says
//! `-invertboost|p2a: Snorlax|[from] move: Topsy-Turvy`. With every stage at 0 it fails.

use super::MoveHooks;
use crate::boosts::Boosts;
use crate::moves::HitOutcome;
use crate::{Arg, Effect, LineKind, MoveId};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, _, target| {
        let boosts = *battle.state.pokemon(target).boosts();
        let mut changed = false;
        for stat in Boosts::STATS {
            let stage = boosts.get(stat);
            if stage != 0 {
                battle.set_boost(target, stat, -stage);
                changed = true;
            }
        }
        if !changed {
            return Ok(HitOutcome::Failed);
        }
        let topsy_turvy = MoveId::new("topsyturvy").expect("a move");
        let args = vec![
            battle.pokemon_arg(target),
            Arg::from_effect(Effect::Move(topsy_turvy)),
        ];
        battle.add(LineKind::InvertBoost, args);
        Ok(HitOutcome::Did)
    },
};
