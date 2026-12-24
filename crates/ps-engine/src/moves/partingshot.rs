//! Parting Shot: lowers its target's Attack and Special Attack, then its user switches
//! out.
//!
//! The user switches out only if one of the stats fell, or the target has Mirror Armor,
//! which turns the drops back on the user (`effects/abilities/mirrorarmor.rs`). If
//! neither fell, as against Clear Body, Showdown takes away the move's switch. It also
//! stays in if its side has no one to bring in. Either way the move hasn't failed: its
//! `onHit` gives back nothing, which Showdown counts as having done something.
//! Otherwise the turn stops for its player to choose who comes in (`self_switch.rs`).

use super::MoveHooks;
use crate::{AbilityId, BoostStat, Effect, MoveId};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, target| {
        let id = MoveId::new("partingshot").expect("Parting Shot is a move");
        let drops = [(BoostStat::Atk, -1), (BoostStat::Spa, -1)];
        let fell = battle.boost(target, &drops, Some(user), Effect::Move(id), false)?;
        // Showdown's `hasAbility`, which a move's Mold Breaker doesn't change: only being
        // off the field, Gastro Acid or Neutralizing Gas do, and the target is on the
        // field while the others aren't ported. So the raw ability is right here, not
        // `Battle::has_ability`.
        let mirror_armor = AbilityId::new("mirrorarmor").expect("an ability");
        if fell || battle.state.pokemon(target).ability() == mirror_armor {
            battle.switch_out(user, id);
        }
        Ok(true)
    },
};
