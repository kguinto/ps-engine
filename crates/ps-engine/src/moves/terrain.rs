//! The moves that set a terrain: Electric Terrain, Grassy Terrain, Misty Terrain and
//! Psychic Terrain.
//!
//! Each sets its terrain for 5 turns, or 8 if its user holds Terrain Extender, replacing
//! any other, and says so (`-fieldstart|move: Misty Terrain`), as Showdown's `setTerrain`
//! (`changes.rs`). It fails if its terrain is there already. What the terrains do is
//! where it's worked out (`conditions/terrain.rs`, `damage/base_power.rs`), Electric and
//! Misty Terrain's keeping statuses and conditions off grounded Pokémon among them.

use super::MoveHooks;
use crate::battle::Battle;
use crate::conditions::Terrain;
use crate::moves::HitOutcome;
use crate::{Effect, PokemonId, StepError};

/// Electric Terrain's.
pub(super) const ELECTRIC: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| set(battle, user, Terrain::ElectricTerrain).map(HitOutcome::from),
};

/// Grassy Terrain's.
pub(super) const GRASSY: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| set(battle, user, Terrain::GrassyTerrain).map(HitOutcome::from),
};

/// Misty Terrain's.
pub(super) const MISTY: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| set(battle, user, Terrain::MistyTerrain).map(HitOutcome::from),
};

/// Psychic Terrain's.
pub(super) const PSYCHIC: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| set(battle, user, Terrain::PsychicTerrain).map(HitOutcome::from),
};

/// Sets the terrain, or says it couldn't because it's there already.
fn set(battle: &mut Battle<'_>, user: PokemonId, terrain: Terrain) -> Result<bool, StepError> {
    battle.set_terrain(terrain, user, Effect::Move(terrain.move_id()))
}
