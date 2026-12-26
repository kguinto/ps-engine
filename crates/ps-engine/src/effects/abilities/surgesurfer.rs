//! Surge Surfer: doubles its holder's Speed on Electric Terrain, as Showdown's
//! `onModifySpe` (`speed.rs`), whether or not its holder is on the ground.

use crate::arithmetic::Modifier;
use crate::conditions::Terrain;
use crate::effects::Hooks;
use crate::speed::ModifySpe;

pub(super) const HOOKS: Hooks = Hooks {
    modify_spe: Some(ModifySpe {
        priority: 0,
        run: |battle, _, speed| {
            if battle.state.field().terrain_is(Terrain::ElectricTerrain) {
                speed.chain(Modifier::DOUBLE);
            }
        },
    }),
    ..Hooks::NONE
};
