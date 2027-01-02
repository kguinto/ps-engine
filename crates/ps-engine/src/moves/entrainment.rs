//! Entrainment: its target takes its user's ability (`ability_change.rs`).
//!
//! Its own check (`onTryHit`) fails it, `-fail` with `[still]`, if the two have the same
//! ability, if the target has Truant or an ability that can't be suppressed, or if the
//! user's ability can't be given (`noentrain`). The new ability is said with
//! `-ability|p2a: Snorlax|Limber|Honey Gather|[from] move: Entrainment|[of] p1a:
//! Lopunny`.

use crate::moves::HitOutcome;
use ps_data::AbilityFlag;

use super::{MoveHooks, OwnTryHit};
use crate::{Effect, MoveId};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: Some(OwnTryHit::Check(|battle, user, target| {
        let mine = battle.state.pokemon(user).ability();
        let yours = battle.state.pokemon(target).ability();
        target != user
            && yours != mine
            && !battle.ability_has(yours, AbilityFlag::Cantsuppress)
            && yours.as_str() != "truant"
            && !battle.ability_has(mine, AbilityFlag::Noentrain)
    })),
    hit: |battle, user, target| {
        let ability = battle.state.pokemon(user).ability();
        let effect = Effect::Move(MoveId::new("entrainment").expect("a move"));
        battle
            .set_ability(target, ability, Some(user), effect)
            .map(HitOutcome::from)
    },
};
