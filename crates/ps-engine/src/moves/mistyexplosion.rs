//! Misty Explosion: half as strong again on Misty Terrain if its user is on the ground.
//!
//! Its own `onBasePower`, sorted with the user's other handlers in the `BasePower`
//! event (`damage/base_power.rs`). Showdown doesn't ask whether its user is in the
//! middle of a two-turn move. It makes its user faint whatever happens, as Explosion
//! does, from its data (`use_move.rs`).

use crate::arithmetic::Modifier;
use crate::conditions::Terrain;
use crate::effects::{BasePower, Hooks};
use crate::grounded::Grounded;

/// Its own handler in the `BasePower` event.
pub(crate) const EVENTS: Hooks = Hooks {
    base_power: Some(BasePower {
        priority: 0,
        run: |battle, _, hit, _| {
            let misty = battle.state.field().terrain_is(Terrain::MistyTerrain);
            let boosted = misty && battle.grounded(hit.user) == Grounded::Yes;
            Ok(boosted.then_some(Modifier::ONE_AND_A_HALF))
        },
    }),
    ..Hooks::NONE
};
