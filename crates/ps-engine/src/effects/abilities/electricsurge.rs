//! Electric Surge: sets Electric Terrain when its holder comes in.

use crate::conditions::Terrain;
use crate::effects::{Hook, Hooks};
use crate::{AbilityId, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    switch_in: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            let ability = AbilityId::new("electricsurge").expect("electricsurge is an ability");
            let terrain = Terrain::ElectricTerrain;
            battle.set_terrain(terrain, holder, Effect::Ability(ability))?;
            Ok(())
        },
    }),
    ..Hooks::NONE
};
