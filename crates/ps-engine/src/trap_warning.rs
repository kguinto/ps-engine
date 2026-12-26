//! The warning that a foe might trap: as each turn starts, after the `TrapPokemon` and
//! `MaybeTrapPokemon` events (`trap_pokemon.rs`), a player is told their Pokémon might be
//! trapped if a foe's species could have a trapping ability, whatever ability the foe has
//! now. Otherwise asking to switch and being refused would tell the player more than
//! they know. This is Showdown's loop over each foe's `species.abilities` in `endTurn`.
//!
//! For each foe on the field that hasn't fainted, and each ability its species can have,
//! in Showdown's order (`0`, `1`, `H`, `S`), the ability's `onFoeMaybeTrapPokemon` runs
//! alone (`singleEvent`), as if the foe had it. In Champions only Shadow Tag has one, and
//! only Mega Gengar can have it (`effects/abilities/shadowtag.rs`); no Pokémon in ps-data
//! can have Arena Trap or Magnet Pull, so they aren't ported. Showdown means to skip the
//! foe's own ability, whose handler the event has run already, but compares the
//! ability's name with its id, which never match, so it runs every one. That matters:
//! it comes after Shed Shell frees its holder at priority -10
//! (`effects/items/shedshell.rs`), so a Shed Shell holder facing a Mega Gengar is still
//! told it might be trapped, though its switch is accepted; and it runs for a Mega
//! Gengar whose Shadow Tag was swapped away, or is suppressed.
//!
//! It's skipped for a Pokémon whose type is known and that can't be trapped, a Ghost
//! type, and Showdown's `singleEvent` passes over it while the Pokémon's own ability is
//! suppressed (`suppressed_abilities.rs`). Showdown also skips a hidden ability that's
//! unreleased, which ps-data doesn't mark and no trapping ability in Champions is. A foe
//! that Illusion disguises is judged by the species it looks like (`illusion.rs`).

use crate::battle::Battle;
use crate::effects;
use crate::trace::Bearer;
use crate::trap_pokemon::{Traps, can_be_trapped};
use crate::{AbilityId, Effect, Handler, PokemonId, StepError};

/// Runs each foe's species' trapping abilities' `onFoeMaybeTrapPokemon` for a Pokémon on
/// the field, which may tell its player it might be trapped.
///
/// # Errors
///
/// None: the handlers can't fail, but run as every single event does.
pub(crate) fn warn(
    battle: &mut Battle<'_>,
    pokemon: PokemonId,
    traps: &mut Traps,
) -> Result<(), StepError> {
    let known = !battle.state.pokemon(pokemon).type_change().unknown;
    if known && !can_be_trapped(battle, pokemon) {
        return Ok(());
    }
    for foe in battle.foes(pokemon) {
        let shown = battle.disguise(foe).unwrap_or(foe);
        let species = &battle.patch.pokedex[battle.state.pokemon(shown).species().data_id()];
        let abilities = &species.abilities;
        let possible: Vec<AbilityId> = [
            Some(&abilities.first),
            abilities.second.as_ref(),
            abilities.hidden.as_ref(),
            abilities.special.as_ref(),
        ]
        .into_iter()
        .flatten()
        .filter_map(|name| AbilityId::new(&ps_data::to_id(name)))
        .collect();
        for ability in possible {
            // An ability that isn't ported has no hooks here; none that can trap is in
            // Champions.
            let Some(hook) =
                effects::ability(ability).and_then(|hooks| hooks.foe_maybe_trap_pokemon)
            else {
                continue;
            };
            if battle.ability_suppressed(pokemon) {
                continue;
            }
            battle.run_single_event(
                Effect::Ability(ability),
                Bearer::Pokemon(pokemon),
                Handler::FoeMaybeTrapPokemon,
                |battle| {
                    hook(battle, Bearer::Pokemon(foe), pokemon, traps);
                    Ok(())
                },
            )?;
        }
    }
    Ok(())
}
