//! Dragon Cheer: raises its ally's critical-hit stage, by 2 if the ally is a Dragon type
//! and by 1 otherwise.
//!
//! It starts a condition on the ally, saying `-start|p1a: Garchomp|move: Dragon Cheer`,
//! which keeps whether the ally was a Dragon type then (Showdown's
//! `effectState.hasDragonType`), so a change of type later, as by Mega Evolution, doesn't
//! change it. It fails if the ally has it already. The condition adds to its holder's
//! critical-hit stage (`damage.rs`), and lasts while its holder is on the field.
//!
//! Showdown's condition also fails to start on a Pokémon with Focus Energy's, and Psych
//! Up and Costar copy it; none of those are ported.
//!
//! In Champions the move has the sound flag, which will matter once Soundproof is
//! ported: it keeps sound moves from landing, an ally's included.

use super::MoveHooks;
use crate::conditions::{ConditionHooks, DragonCheer, Volatile};
use crate::{Arg, Effect, LineKind, MoveId, TypeName};

/// What the condition does beyond raising the stage: it lasts while its holder is on the
/// field.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: None,
    end: None,
    no_copy: false,
    drag_out: None,
};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, _, target| {
        let pokemon = battle.state.pokemon(target);
        if pokemon.volatiles().get::<DragonCheer>().is_some() {
            return Ok(false);
        }
        let dragon = pokemon.types().contains(&TypeName::Dragon);
        battle.start_volatile(target, Volatile::DragonCheer(DragonCheer { dragon }), None);
        let cheer = Effect::Move(MoveId::new("dragoncheer").expect("Dragon Cheer is a move"));
        let args = vec![Arg::Pokemon(battle.pokemon_ref(target)), Arg::Effect(cheer)];
        battle.add(LineKind::VolatileStart, args);
        Ok(true)
    },
};
