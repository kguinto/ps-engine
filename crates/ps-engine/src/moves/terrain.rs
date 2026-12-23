//! The moves that set a terrain: Electric Terrain, Grassy Terrain, Misty Terrain and
//! Psychic Terrain.
//!
//! Each sets its terrain for 5 turns, or 8 if its user holds Terrain Extender, replacing
//! any other, and says so (`-fieldstart|move: Misty Terrain`), as Showdown's
//! `setTerrain` (`changes.rs`). It fails if its terrain is there already. What the
//! terrains do is where it's worked out (`conditions/terrain.rs`,
//! `damage/base_power.rs`, `hit_steps.rs`), and Electric and Misty Terrain keeping statuses and conditions off
//! grounded Pokémon is with the other guards, before Safeguard (`status_guards.rs`).

use super::MoveHooks;
use crate::battle::Battle;
use crate::conditions::Terrain;
use crate::{Effect, PokemonId};

/// Electric Terrain's.
pub(super) const ELECTRIC: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| Ok(set(battle, user, Terrain::ElectricTerrain)),
};

/// Grassy Terrain's.
pub(super) const GRASSY: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| Ok(set(battle, user, Terrain::GrassyTerrain)),
};

/// Misty Terrain's.
pub(super) const MISTY: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| Ok(set(battle, user, Terrain::MistyTerrain)),
};

/// Psychic Terrain's.
pub(super) const PSYCHIC: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| Ok(set(battle, user, Terrain::PsychicTerrain)),
};

/// Sets the terrain, or says it couldn't because it's there already.
fn set(battle: &mut Battle<'_>, user: PokemonId, terrain: Terrain) -> bool {
    if battle.state.field().terrain_is(terrain) {
        return false;
    }
    battle.set_terrain(terrain, user, Effect::Move(terrain.move_id()));
    true
}
