//! Psych Up: its user copies its target's stat stages, and the raises of the
//! critical-hit stage from Dragon Cheer and Focus Energy.
//!
//! Its `onHit` sets each of the user's stages to the target's, with no line for each and
//! no event, so nothing can stop it. Then it copies the conditions that raise the
//! target's critical-hit stage in place of the user's own (`crit_raises.rs`). Last it
//! says `-copyboost|p1a: Alakazam|p2a: Dragonite|[from] move: Psych Up`.

use super::MoveHooks;
use crate::boosts::Boosts;
use crate::moves::HitOutcome;
use crate::{Arg, Effect, LineKind, MoveId};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, target| {
        let boosts = *battle.state.pokemon(target).boosts();
        for stat in Boosts::STATS {
            battle.set_boost(user, stat, boosts.get(stat));
        }
        let psych_up = Effect::Move(MoveId::new("psychup").expect("a move"));
        battle.copy_crit_raises(user, target, user, psych_up)?;
        let args = vec![
            battle.pokemon_arg(user),
            battle.pokemon_arg(target),
            Arg::from_effect(psych_up),
        ];
        battle.add(LineKind::CopyBoost, args);
        Ok(HitOutcome::Did)
    },
};
