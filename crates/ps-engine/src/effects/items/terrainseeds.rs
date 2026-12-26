//! The terrain seeds: Electric Seed and Grassy Seed raise their holder's Defense by one
//! stage, Misty Seed and Psychic Seed its Special Defense, each used up on its own
//! terrain.
//!
//! A seed is used as its holder comes in on its terrain, after the effects that act then
//! at the default priority, as Showdown's `onSwitchInPriority` is -1 (`switch_in.rs`),
//! and as it's given to a Pokémon on the field, as by Trick (`item_transfer.rs`).
//! Otherwise it's used as its terrain starts, in the `TerrainChange` event, which runs on
//! everyone on the field, fastest first (`terrain_change.rs`). So a seed holder that
//! comes in beside a Pokémon whose Surge ability sets its terrain uses it as the terrain
//! starts, or as it comes in itself, whichever comes first. Whether its holder is on the
//! ground doesn't matter.
//!
//! The `-enditem` line comes first, then the raise from the item's data, naming it, then
//! it's gone, as any item used up (`held_items.rs`). A holder that ignores its item, as
//! under Klutz or Magic Room, keeps it: Showdown's own `onStart` asks, as `Start` runs
//! for an ignored item, and `TerrainChange` leaves it out (`ignored_items.rs`).

use crate::battle::Battle;
use crate::conditions::Terrain;
use crate::effects::{Hook, Hooks};
use crate::{Effect, ItemId, PokemonId, StepError};

/// The seed's hooks, if `id` is one.
pub(super) fn hooks(id: &str) -> Option<Hooks> {
    Some(match id {
        "electricseed" => seed(|battle, holder| used(battle, holder, Terrain::ElectricTerrain)),
        "grassyseed" => seed(|battle, holder| used(battle, holder, Terrain::GrassyTerrain)),
        "mistyseed" => seed(|battle, holder| used(battle, holder, Terrain::MistyTerrain)),
        "psychicseed" => seed(|battle, holder| used(battle, holder, Terrain::PsychicTerrain)),
        _ => return None,
    })
}

/// A seed's hooks, each using it up on its terrain.
const fn seed(run: fn(&mut Battle<'_>, PokemonId) -> Result<(), StepError>) -> Hooks {
    Hooks {
        switch_in: Some(Hook { priority: -1, run }),
        terrain_change: Some(run),
        ..Hooks::NONE
    }
}

/// Uses up the holder's seed if `terrain` is up and the holder doesn't ignore it.
fn used(battle: &mut Battle<'_>, holder: PokemonId, terrain: Terrain) -> Result<(), StepError> {
    // `TerrainChange` leaves out an item its holder ignores, so this asks only for
    // `Start`, where Showdown's own handler does.
    if battle.ignoring_item(holder) || !battle.state.field().terrain_is(terrain) {
        return Ok(());
    }
    let Some(id) = battle.state.pokemon(holder).item() else {
        return Ok(());
    };
    if !battle.use_item(holder) {
        return Ok(());
    }
    let changes = boosts(battle, id);
    battle.boost(holder, &changes, Some(holder), Effect::Item(id), false)?;
    battle.use_up_item(holder)
}

/// The stat changes in an item's data.
fn boosts(battle: &Battle<'_>, id: ItemId) -> Vec<(crate::BoostStat, i8)> {
    battle.patch.items[id.as_str()]
        .boosts
        .as_ref()
        .map(|table| crate::moves::changes(table, id.as_str()))
        .unwrap_or_default()
}
