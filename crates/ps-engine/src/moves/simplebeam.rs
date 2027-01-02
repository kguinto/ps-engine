//! Simple Beam: its target's ability becomes Simple (`ability_change.rs`).
//!
//! Its own check (`onTryHit`) fails it, `-fail` with `[still]`, against a target that
//! has Simple or Truant already, or an ability that can't be suppressed. The new ability
//! is said with `-ability|p2a: Snorlax|Simple|Honey Gather|[from] move: Simple Beam`.

use crate::moves::HitOutcome;
use ps_data::AbilityFlag;

use super::{MoveHooks, OwnTryHit};
use crate::{AbilityId, Effect, MoveId};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: Some(OwnTryHit::Check(|battle, _, target| {
        let ability = battle.state.pokemon(target).ability();
        !battle.ability_has(ability, AbilityFlag::Cantsuppress)
            && !["simple", "truant"].contains(&ability.as_str())
    })),
    hit: |battle, _, target| {
        let simple = AbilityId::new("simple").expect("an ability");
        let effect = Effect::Move(MoveId::new("simplebeam").expect("a move"));
        battle
            .set_ability(target, simple, None, effect)
            .map(HitOutcome::from)
    },
};
