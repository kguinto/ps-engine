//! Gastro Acid: its target's ability does nothing while it stays on the field.
//!
//! Its own check (`onTryHit`) fails it, `-fail` with `[still]`, against an ability that
//! can't be suppressed (`cantsuppress`, as Disguise). Then it starts a condition on the
//! target, failing if it's already there, and effects that keep conditions off are asked
//! first (`status_guards.rs`). As it starts it says `-endability|p2a: Flygon`, and the
//! ability ends as if its holder had lost it (`ability_end.rs`), as Slow Start's does.
//! The condition has no end of its own: it goes when its holder leaves the field.
//!
//! While it's there, its holder's ability is suppressed (`suppressed_abilities.rs`),
//! unless the ability can't be, which can only come about by Baton Pass, as Gastro Acid
//! can't start on one and no move gives one. Baton Pass passes it on, as Showdown has
//! no `noCopy` for it, but its `onCopy` takes it away again, with nothing said, from a
//! Pokémon coming in whose ability can't be suppressed (`conditions/copy_volatiles.rs`).
//!
//! Showdown's checks for the item Ability Shield, in its `onTryHit` and as it starts,
//! can't come up: Champions doesn't have it.
//!
//! It also holds the state struct [`GastroAcid`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use crate::moves::HitOutcome;
use ps_data::AbilityFlag;
use serde::{Deserialize, Serialize};

use super::{MoveHooks, OwnTryHit};
use crate::Visibility;
use crate::battle::Battle;
use crate::conditions::{At, ConditionHooks, Volatile};
use crate::{Effect, LineKind, MoveId, PokemonId};

fn effect() -> Effect {
    Effect::Move(MoveId::new("gastroacid").expect("Gastro Acid is a move"))
}

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: Some(OwnTryHit::Check(|battle, _, target| {
        let ability = battle.state.pokemon(target).ability();
        !battle.ability_has(ability, AbilityFlag::Cantsuppress)
    })),
    hit: |battle, user, target| {
        // Showdown's `addVolatile` fails on a Pokémon that has it already.
        if battle.state.pokemon(target).hp() == 0 || has(battle, target) {
            return Ok(HitOutcome::Failed);
        }
        if let Some(refusal) = battle.volatile_refused(target, "gastroacid", user, effect())? {
            return Ok(refusal.into());
        }
        battle.start_volatile(target, Volatile::GastroAcid(GastroAcid {}), None);
        let args = vec![battle.pokemon_arg(target)];
        battle.add(LineKind::EndAbility, args);
        battle.end_ability(target)?;
        Ok(HitOutcome::Did)
    },
};

/// What the condition does beyond suppressing its holder's ability: nothing, as it has
/// no end of its own.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: None,
    end: None,
    no_copy: false,
    visibility: Visibility::Log,
};

/// Whether a Pokémon is under Gastro Acid.
pub(crate) fn has(battle: &Battle<'_>, pokemon: PokemonId) -> bool {
    battle
        .state
        .pokemon(pokemon)
        .volatiles()
        .get::<GastroAcid>()
        .is_some()
}

/// Its `onCopy`, as Baton Pass passes it to a Pokémon coming in: it takes itself away, with
/// nothing said, if that Pokémon's ability can't be suppressed.
pub(crate) fn copied(battle: &mut Battle<'_>, holder: PokemonId) {
    let ability = battle.state.pokemon(holder).ability();
    if battle.ability_has(ability, AbilityFlag::Cantsuppress) {
        battle.remove_condition(At::Volatile(holder, "gastroacid"));
    }
}

/// Gastro Acid's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct GastroAcid {}
