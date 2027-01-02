//! Belly Drum: its user gives half its maximum HP to raise its Attack as far as it goes.
//!
//! It fails, with `-fail` and `[still]`, if its user has no more than half its HP left
//! (compared with half exactly, not rounded), its Attack is already at +6, or its
//! maximum HP is 1. Otherwise it takes half its user's maximum HP, rounded down, with
//! no cause, as Showdown's `directDamage`, which nothing can change and which can't
//! knock it out, as the user has more than that. Then it raises its Attack by 12, which
//! the cap makes whatever takes it to +6. Showdown writes that as
//! `-setboost|p1a: Charizard|atk|6|[from] move: Belly Drum` rather than a `-boost`
//! (`stat_changes.rs`). The raise can still be stopped as any other is, such as when
//! the user's foes have no Pokémon left; the move doesn't fail then.

use super::MoveHooks;
use crate::moves::HitOutcome;
use crate::{BoostStat, Effect, MoveId};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| {
        let pokemon = battle.state.pokemon(user);
        let (hp, max) = (pokemon.hp(), pokemon.stats().hp);
        if u32::from(hp) * 2 <= u32::from(max) || pokemon.boosts().atk >= 6 || max == 1 {
            return Ok(HitOutcome::Failed);
        }
        super::substitute::direct_damage(battle, user, u32::from(max / 2));
        battle.boost(user, &[(BoostStat::Atk, 12)], Some(user), effect(), false)?;
        Ok(HitOutcome::Did)
    },
};

fn effect() -> Effect {
    Effect::Move(MoveId::new("bellydrum").expect("Belly Drum is a move"))
}

/// Whether a change to stats comes from Belly Drum, which Showdown writes as
/// `-setboost`, naming the stage the stat ends at.
pub(crate) fn sets_boost(effect: Effect) -> bool {
    effect == self::effect()
}
