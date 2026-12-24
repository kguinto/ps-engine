//! Shadow Tag: foes next to its holder can't switch out, unless they have Shadow Tag
//! too or are Ghost types.
//!
//! As each turn starts, it traps each such foe out of sight (Showdown's
//! `onFoeTrapPokemon`), and tells it it might be trapped (`onFoeMaybeTrapPokemon`), in
//! the `TrapPokemon` and `MaybeTrapPokemon` events (`trap_pokemon.rs`). In doubles every
//! foe is next to it. A Ghost type can't be trapped, which the events see to. A switch is
//! refused while trapped (`turn_choice.rs`).

use crate::effects::Hooks;

/// Whether a Pokémon has Shadow Tag itself, which keeps a foe's from trapping it.
fn has_shadow_tag(battle: &crate::battle::Battle<'_>, pokemon: crate::PokemonId) -> bool {
    battle.state.pokemon(pokemon).ability().as_str() == "shadowtag"
}

pub(super) const HOOKS: Hooks = Hooks {
    foe_trap_pokemon: Some(|battle, _, pokemon, traps| {
        if !has_shadow_tag(battle, pokemon) {
            traps.try_trap(battle, pokemon, true);
        }
    }),
    foe_maybe_trap_pokemon: Some(|battle, _, pokemon, traps| {
        if !has_shadow_tag(battle, pokemon) {
            traps.maybe_trapped = true;
        }
    }),
    ..Hooks::NONE
};
