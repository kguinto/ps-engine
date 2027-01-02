//! Worry Seed: its target's ability becomes Insomnia (`ability_change.rs`), which wakes
//! it if it's asleep.
//!
//! A target with Truant or Insomnia is immune, `-immune|p2a: Snorlax`, as its
//! `onTryImmunity` asks before accuracy is checked. Showdown compares the ability itself
//! there (`target.ability`), not `hasAbility`, so the target is immune even under Gastro
//! Acid. Then its own check (`onTryHit`)
//! fails it, `-fail` with `[still]`, against an ability that can't be suppressed. The
//! new ability is said with `-ability|p2a: Snorlax|Insomnia|Honey Gather|[from] move:
//! Worry Seed`, and a sleeping target then wakes, `-curestatus|p2a: Snorlax|slp|[msg]`.

use crate::moves::HitOutcome;
use ps_data::{AbilityFlag, StatusId};

use super::{MoveHooks, OwnTryHit};
use crate::effects::Hooks;
use crate::{AbilityId, Effect, MoveId};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: Some(OwnTryHit::Check(|battle, _, target| {
        let ability = battle.state.pokemon(target).ability();
        !battle.ability_has(ability, AbilityFlag::Cantsuppress)
    })),
    hit: |battle, _, target| {
        let insomnia = AbilityId::new("insomnia").expect("an ability");
        let effect = Effect::Move(MoveId::new("worryseed").expect("a move"));
        if !battle.set_ability(target, insomnia, None, effect)? {
            return Ok(HitOutcome::Failed);
        }
        if battle.state.pokemon(target).status() == Some(StatusId::Slp) {
            battle.cure_status(target);
        }
        Ok(HitOutcome::Did)
    },
};

/// What it does at the moments the event runner runs: its `onTryImmunity`.
pub(super) const EVENTS: Hooks = Hooks {
    try_immunity: Some(|battle, target, _| {
        let ability = battle.state.pokemon(target).ability();
        Ok(!["truant", "insomnia"].contains(&ability.as_str()))
    }),
    ..Hooks::NONE
};
