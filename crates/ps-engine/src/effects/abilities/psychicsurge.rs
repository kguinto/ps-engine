//! Psychic Surge: sets Psychic Terrain when its holder comes in.

use crate::conditions::Terrain;
use crate::effects::{Hook, Hooks};
use crate::{AbilityId, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    switch_in: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            let ability = AbilityId::new("psychicsurge").expect("psychicsurge is an ability");
            let terrain = Terrain::PsychicTerrain;
            battle.set_terrain(terrain, holder, Effect::Ability(ability))?;
            Ok(())
        },
    }),
    ..Hooks::NONE
};
