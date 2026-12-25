//! Light Ball: doubles a Pikachu's Attack and Special Attack as it attacks, at the
//! same priority as Choice Band. Showdown asks about the holder's base species, so
//! any Pikachu forme gets it, and nothing else does.
//!
//! The engine's species of a Pokémon changes only for good (`Pokemon::set_forme`), as
//! Showdown's base species does, so the two agree. Transform, which changes Showdown's
//! species but not its base species, isn't ported; when it is, this has to keep reading
//! the species the Pokémon had before it transformed.

use crate::PokemonId;
use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::effects::{Hooks, ModifyStat};

const DOUBLE_FOR_PIKACHU: ModifyStat = ModifyStat {
    priority: 1,
    run: |battle, holder, _| Ok(double(battle, holder)),
};

pub(super) const HOOKS: Hooks = Hooks {
    modify_atk: Some(DOUBLE_FOR_PIKACHU),
    modify_spa: Some(DOUBLE_FOR_PIKACHU),
    ..Hooks::NONE
};

fn double(battle: &Battle<'_>, holder: PokemonId) -> Option<Modifier> {
    let species = &battle.patch.pokedex[battle.state.pokemon(holder).species().data_id()];
    let base = species.base_species.as_deref().unwrap_or(&species.name);
    (base == "Pikachu").then_some(Modifier::DOUBLE)
}
