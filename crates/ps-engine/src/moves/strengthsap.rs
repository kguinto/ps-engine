//! Strength Sap: lowers its target's Attack by one stage, and heals its user by the
//! target's Attack.
//!
//! Its `onHit` fails if the target's Attack is already at -6. Otherwise it takes the
//! target's Attack stat at its stage, before the drop and before any effect changes it
//! (Showdown's `getStat` with `unmodified`, which Unaware doesn't reach), then lowers the
//! Attack as part of what the move does itself (`isSelf`), so a drop that Clear Body
//! keeps out still lets the move heal. Then it heals its user by that much, through the
//! `TryHeal` event (`try_heal.rs`), where Big Root strengthens it and the target's
//! Liquid Ooze turns it into damage. The move fails only if neither the drop nor the
//! heal did anything, as at full HP against a Pokémon whose drop is kept out.

use crate::moves::HitOutcome;
use ps_data::StatIdExceptHp;

use super::MoveHooks;
use crate::damage::stat_at;
use crate::{BoostStat, Effect, MoveId};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, target| {
        let stage = battle.state.pokemon(target).boosts().atk;
        if stage == -6 {
            return Ok(HitOutcome::Failed);
        }
        let attack = stat_at(battle, target, StatIdExceptHp::Atk, stage);
        let strength_sap = Effect::Move(MoveId::new("strengthsap").expect("a move"));
        let lowered = battle.boost_as_self(target, &[(BoostStat::Atk, -1)], user, strength_sap)?;
        let healed = battle.heal(user, attack, (strength_sap, target))?;
        Ok(HitOutcome::from(lowered || healed > 0))
    },
};
