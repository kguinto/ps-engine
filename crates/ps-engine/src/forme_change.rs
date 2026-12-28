//! Changing a Pokémon's forme mid-battle: Showdown's `formeChange` and `setSpecies`, as
//! Champions changes them. Mega Evolution (`mega.rs`) and the abilities that change their
//! holder's forme use it.
//!
//! The Pokémon's species, types and stats become the forme's, and its recorded Speed its
//! new Speed stat. Its HP stays as it is: Showdown works out a new maximum HP only for a
//! forme that lasts the rest of the battle, and the engine stops with an error for one
//! whose base HP differs, which no forme the engine plays into has.
//!
//! A forme lasts either the rest of the battle or while the Pokémon is on the field
//! ([`FormeLasts`]). One that lasts the rest of the battle becomes its base forme, which
//! its details show from then on: the log says `detailschange`, then `-mega` for a Mega
//! Stone, and the Pokémon takes the forme's ability, as its base ability too. Its new
//! ability starts, as when it comes in, after its old one ends (`ability_end.rs`).
//! Disguise's busted forme keeps its ability, as Showdown's exception for
//! Disguise and Ice Face says. One that lasts while it's on the field says
//! `-formechange`, with `[from]` the ability that caused it when the caller passes one,
//! and keeps its ability; it goes back to its base forme as it leaves the field
//! (`Pokemon::leave_field`), as Showdown's `clearVolatile` does. Champions doesn't change
//! a Mega Evolved Pokémon back when it faints, unlike Showdown's other formats.
//!
//! Champions' `formeChange` has no default for its source, unlike Showdown's own, which
//! takes the effect whose handler is running. So a call that names none, as Stance
//! Change's, says no `[from]`: callers pass exactly what Showdown's call passes.
//!
//! Transform changes the species but not the base species, nor the stats its player's
//! request shows (Showdown's `setSpecies` with `isTransform`), and is in `transform.rs`.
//! A forme's weight is its species', which is read where it's needed (`weight.rs`).
//!
//! Not handled, because nothing in Champions reaches it yet: a change of forme while
//! Illusion disguises the Pokémon, which shows the species it looks like (no Pokémon
//! with Illusion changes forme); and a forme with no source that lasts the rest of the
//! battle, as Terastal formes, which keeps a `cantsuppress` ability.

use std::borrow::Cow;

use ps_data::AbilityFlag;

use crate::battle::Battle;
use crate::{
    AbilityId, Arg, Effect, FormeLasts, ItemId, LineKind, PokemonId, SpeciesId, StepError, effects,
};

/// The abilities whose forme change keeps them: Showdown's exception in `formeChange`.
const KEEP_ABILITY: [&str; 2] = ["disguise", "iceface"];

/// The ability a Pokémon would take with a change of forme, if it takes one: the forme's
/// first, for a forme that lasts the rest of the battle, unless the change keeps it.
fn ability_taken(
    battle: &Battle<'_>,
    pokemon: PokemonId,
    species: SpeciesId,
    source: Option<Effect>,
    lasts: FormeLasts,
) -> Option<AbilityId> {
    if lasts == FormeLasts::WhileOnField {
        return None;
    }
    match source {
        Some(Effect::Ability(ability)) if KEEP_ABILITY.contains(&ability.as_str()) => {
            return None;
        }
        // A Terastal forme keeps an ability that can't be suppressed.
        None => {
            let current = battle.state.pokemon(pokemon).ability();
            if battle.patch.abilities[current.as_str()]
                .flags
                .contains(&AbilityFlag::Cantsuppress)
            {
                return None;
            }
        }
        Some(_) => {}
    }
    let data = battle.patch.pokedex[species.data_id()];
    Some(
        AbilityId::new(&ps_data::to_id(&data.abilities.first)).expect("a species' abilities exist"),
    )
}

/// Checks that the engine can play a change of forme, before anything changes: a forme
/// that lasts the rest of the battle has the same base HP, and the ability it gives is
/// ported.
pub(crate) fn supported(
    battle: &Battle<'_>,
    pokemon: PokemonId,
    species: SpeciesId,
    source: Option<Effect>,
    lasts: FormeLasts,
) -> Result<(), StepError> {
    let data = battle.patch.pokedex[species.data_id()];
    let now = battle.patch.pokedex[battle.state.pokemon(pokemon).species().data_id()];
    // Unreachable in Champions: in ps-data, the only formes of one species with a
    // different base HP are regional or set before battle (Hisuian formes, Gourgeist's
    // sizes, Lycanroc's, Indeedee's, Floette-Eternal's), none of which a battle changes
    // into; every forme a battle changes into, Mega Evolutions included, keeps its base HP.
    if lasts == FormeLasts::RestOfBattle && data.base_stats.hp != now.base_stats.hp {
        return Err(StepError::Unported(Cow::Owned(format!(
            "change of forme into {}, whose base HP differs",
            data.name
        ))));
    }
    if let Some(ability) = ability_taken(battle, pokemon, species, source, lasts)
        && effects::ability(ability).is_none()
    {
        let name = &battle.patch.abilities[ability.as_str()].name;
        return Err(StepError::Unported(Cow::Owned(format!("ability: {name}"))));
    }
    Ok(())
}

/// Changes a Pokémon's forme, as Showdown's `formeChange`, caused by `source` as Showdown's
/// call passes it.
///
/// # Errors
///
/// If the engine can't play the change ([`supported`]), or the new ability's start fails.
pub(crate) fn change_forme(
    battle: &mut Battle<'_>,
    pokemon: PokemonId,
    species: SpeciesId,
    source: Option<Effect>,
    lasts: FormeLasts,
) -> Result<(), StepError> {
    change_forme_saying(
        battle,
        pokemon,
        species,
        source,
        lasts,
        Arg::Text(Cow::Borrowed("")),
    )
}

/// As [`change_forme`], with Showdown's `message` for a forme that lasts while the
/// Pokémon is on the field, which its `-formechange` line has after the forme: `[msg]`
/// for Forecast's, which the client words as a message.
///
/// # Errors
///
/// As [`change_forme`].
pub(crate) fn change_forme_saying(
    battle: &mut Battle<'_>,
    pokemon: PokemonId,
    species: SpeciesId,
    source: Option<Effect>,
    lasts: FormeLasts,
    message: Arg,
) -> Result<(), StepError> {
    supported(battle, pokemon, species, source, lasts)?;
    let patch = battle.patch;
    let taken = ability_taken(battle, pokemon, species, source, lasts);
    let base_ability = taken.unwrap_or_else(|| battle.state.pokemon(pokemon).base_ability());
    battle.write_forme(pokemon, species, base_ability, lasts, patch);
    let shown = battle.pokemon_arg(pokemon);
    let data = patch.pokedex[species.data_id()];
    match lasts {
        FormeLasts::RestOfBattle => {
            let details = Arg::Details(battle.pokemon_ref(pokemon));
            battle.add(LineKind::DetailsChange, vec![shown.clone(), details]);
            if let Some(Effect::Item(_)) = source {
                let base = data.base_species.as_deref().unwrap_or(&data.name);
                let base =
                    SpeciesId::new(&ps_data::to_id(base)).expect("a forme's base species exists");
                let stone = data
                    .required_item
                    .as_deref()
                    .and_then(|name| ItemId::new(&ps_data::to_id(name)))
                    .expect("a Mega forme needs an item");
                battle.add(
                    LineKind::Mega,
                    vec![shown, Arg::Species(base), Arg::Effect(Effect::Item(stone))],
                );
            }
        }
        FormeLasts::WhileOnField => {
            let mut args = vec![shown, Arg::Species(species), message];
            if let Some(effect @ Effect::Ability(_)) = source {
                args.push(Arg::from_effect(effect));
            }
            battle.add(LineKind::FormeChange, args);
        }
    }
    let Some(ability) = taken else {
        return Ok(());
    };
    // Showdown's `setAbility` ends the old ability, makes the new one's state anew and
    // starts it.
    battle.end_ability(pokemon)?;
    battle.write_ability(pokemon, ability);
    battle.number_ability(pokemon);
    battle.start_ability(pokemon)
}
