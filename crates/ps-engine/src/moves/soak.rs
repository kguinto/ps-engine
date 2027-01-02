//! Soak and Magic Powder: make the target a Water type, or a Psychic type, alone.
//!
//! Each move's `onHit` sets the target's types to the move's type (`set_type.rs`),
//! taking away any type added, and says so: `-start|p2a: Snorlax|typechange|Water`.
//! Neither does anything to a target whose types, as Showdown lists them with any type
//! added, are that type alone already. Soak then says so itself, `-fail|p2a: Snorlax`,
//! with no `[still]`, as its `onHit` gives Showdown's `null`; Magic Powder fails as a
//! move does, `-fail` at its user with `[still]`. Magic Powder is a powder move, which
//! Grass types aren't affected by (`hit_steps.rs`).

use super::MoveHooks;
use crate::battle::Battle;
use crate::moves::HitOutcome;
use crate::pokemon_types::PokemonType;
use crate::{LineKind, PokemonId, TypeName};

pub(super) const SOAK: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, _, target| {
        // Showdown's `null`: it says it failed itself, at its target, and the move fails.
        if !become_only(battle, target, TypeName::Water) {
            let args = vec![battle.pokemon_arg(target)];
            battle.add(LineKind::Fail, args);
            return Ok(HitOutcome::Quiet);
        }
        Ok(HitOutcome::Did)
    },
};

pub(super) const MAGIC_POWDER: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, _, target| {
        Ok(HitOutcome::from(become_only(
            battle,
            target,
            TypeName::Psychic,
        )))
    },
};

/// Makes the target `kind` alone, unless it is already. Says whether it did.
fn become_only(battle: &mut Battle<'_>, target: PokemonId, kind: TypeName) -> bool {
    let to = PokemonType::Typed(kind);
    if battle.state.pokemon(target).listed_types(true) == [to] {
        return false;
    }
    battle.set_type(target, vec![to]);
    battle.say_types(target, None);
    true
}
