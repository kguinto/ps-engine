//! Grassy Glide: gets +1 priority on Grassy Terrain if its user is on the ground.
//!
//! Its own `onModifyPriority`, asked alone before anyone else's each time the moves
//! still to come are sorted (`move_priority.rs`). Showdown doesn't ask whether its user
//! is in the middle of a two-turn move, and the priority it gives is the one Psychic
//! Terrain reads as the move hits.

use crate::conditions::Terrain;
use crate::effects::Hooks;
use crate::grounded::Grounded;
use crate::move_priority::ModifyPriority;

/// Its own handler in the `ModifyPriority` event.
pub(crate) const EVENTS: Hooks = Hooks {
    modify_priority: Some(ModifyPriority {
        priority: 0,
        run: |battle, user, _, priority| {
            let grassy = battle.state.field().terrain_is(Terrain::GrassyTerrain);
            (grassy && battle.grounded(user) == Grounded::Yes).then_some(priority + 1)
        },
    }),
    ..Hooks::NONE
};
