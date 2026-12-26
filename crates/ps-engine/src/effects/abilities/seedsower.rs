//! Seed Sower: sets Grassy Terrain whenever an attack hurts its holder, even one that
//! knocks it out.
//!
//! It sets the terrain as Grassy Surge does (`grassysurge.rs`), and does nothing if
//! Grassy Terrain is already there.

use crate::conditions::Terrain;
use crate::effects::{DamagingHit, Hooks};
use crate::{AbilityId, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    damaging_hit: Some(DamagingHit {
        order: None,
        run: |battle, holder, _, _| {
            let ability = Effect::Ability(AbilityId::new("seedsower").expect("an ability"));
            battle.set_terrain(Terrain::GrassyTerrain, holder, ability)?;
            Ok(())
        },
    }),
    ..Hooks::NONE
};
