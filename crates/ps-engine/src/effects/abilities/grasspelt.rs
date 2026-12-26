//! Grass Pelt: raises its holder's Defense by half on Grassy Terrain, whether or not its
//! holder is on the ground.
//!
//! Showdown's priority for it is 6, after the weather's change to Defense. It's
//! breakable, so a move that ignores abilities, as Mold Breaker's do, ignores it
//! (`broken_abilities.rs`).

use crate::arithmetic::Modifier;
use crate::conditions::Terrain;
use crate::effects::{Hooks, ModifyStat};

pub(super) const HOOKS: Hooks = Hooks {
    modify_defense: Some(ModifyStat {
        priority: 6,
        run: |battle, _, _| {
            let grassy = battle.state.field().terrain_is(Terrain::GrassyTerrain);
            Ok(grassy.then_some(Modifier::ONE_AND_A_HALF))
        },
    }),
    ..Hooks::NONE
};
