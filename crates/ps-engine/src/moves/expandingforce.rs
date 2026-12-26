//! Expanding Force: on Psychic Terrain, if its user is on the ground, it's half as
//! strong again and hits both foes.
//!
//! Its own `onBasePower`, sorted with the user's other handlers in the `BasePower`
//! event (`damage/base_power.rs`), strengthens it. Its own `onModifyMove`, as it's used
//! (`modify_move.rs`), makes it a spread move, aimed at every foe next to its user, so
//! it's aimed again, with a foe picked afresh for its `move` line (`spread_target.rs`),
//! and does three quarters of its damage to each when it hits both. Showdown doesn't ask
//! whether its user is in the middle of a two-turn move.

use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::conditions::Terrain;
use crate::effects::{BasePower, Hooks};
use crate::grounded::Grounded;
use crate::modify_move::ModifyMove;
use crate::{MoveTarget, PokemonId};

/// Its own handlers in the events.
pub(crate) const EVENTS: Hooks = Hooks {
    base_power: Some(BasePower {
        priority: 0,
        run: |battle, _, hit, _| Ok(boosted(battle, hit.user).then_some(Modifier::ONE_AND_A_HALF)),
    }),
    modify_move: Some(ModifyMove {
        priority: 0,
        run: |battle, _, user, _, usable| {
            if boosted(battle, user) {
                usable.target = MoveTarget::AllAdjacentFoes;
            }
            Ok(true)
        },
    }),
    ..Hooks::NONE
};

/// Whether Psychic Terrain is up and the user is on the ground.
fn boosted(battle: &Battle<'_>, user: PokemonId) -> bool {
    battle.state.field().terrain_is(Terrain::PsychicTerrain)
        && battle.grounded(user) == Grounded::Yes
}
