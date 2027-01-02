//! Role Play: its user copies its target's ability (`ability_change.rs`).
//!
//! Its own check (`onTryHit`) fails it, `-fail` with `[still]`, if the two have the same
//! ability, if the target's can't be copied (`failroleplay`), or if the user's can't be
//! suppressed. The new ability is said with `-ability|p1a: Alakazam|Limber|Honey
//! Gather|[from] move: Role Play|[of] p2a: Lopunny`. Protect doesn't stop it, and it
//! gets past a substitute, as its data says.

use crate::moves::HitOutcome;
use ps_data::AbilityFlag;

use super::{MoveHooks, OwnTryHit};
use crate::{Effect, MoveId};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: Some(OwnTryHit::Check(|battle, user, target| {
        let mine = battle.state.pokemon(user).ability();
        let yours = battle.state.pokemon(target).ability();
        yours != mine
            && !battle.ability_has(yours, AbilityFlag::Failroleplay)
            && !battle.ability_has(mine, AbilityFlag::Cantsuppress)
    })),
    hit: |battle, user, target| {
        let ability = battle.state.pokemon(target).ability();
        let effect = Effect::Move(MoveId::new("roleplay").expect("a move"));
        battle
            .set_ability(user, ability, Some(target), effect)
            .map(HitOutcome::from)
    },
};
