//! Grassy Surge: sets Grassy Terrain when its holder comes in.

use crate::conditions::Terrain;
use crate::effects::{Hook, Hooks};
use crate::{AbilityId, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    switch_in: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            let ability = AbilityId::new("grassysurge").expect("grassysurge is an ability");
            let terrain = Terrain::GrassyTerrain;
            battle.set_terrain(terrain, holder, Effect::Ability(ability))?;
            Ok(())
        },
    }),
    ..Hooks::NONE
};
