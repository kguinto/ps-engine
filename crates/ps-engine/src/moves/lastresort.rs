//! Last Resort, as far as it acts before it's used: in Champions, from patch 2026.9.9, it
//! disables itself until its user has used each of its other moves, or if its user has
//! no others.
//!
//! That's Champions' own `onDisableMove` on the move, which Showdown runs for each of a
//! Pokémon's moves as the turn starts, alone, with `singleEvent`, after the
//! `DisableMove` event (`options/restrictions.rs`). The Showdown each earlier patch is
//! checked against doesn't have it. Using the move isn't ported: its `onTry` stops the
//! battle with an error naming it.

use crate::effects::Hooks;
use crate::{MoveId, PatchId};

/// The first patch in which Last Resort disables itself.
const DISABLES_FROM: PatchId = PatchId {
    year: 2026,
    month: 9,
    day: 9,
};

/// What the move does at the moments the event runner runs: it disables itself as the
/// turn starts (`onDisableMove`).
pub(super) const EVENTS: Hooks = Hooks {
    disable_move: Some(|battle, _, pokemon, disabled| {
        if battle.state.patch() < DISABLES_FROM {
            return Ok(());
        }
        let moves = battle.state.pokemon(pokemon).moves();
        let others_unused = moves.len() < 2
            || moves
                .iter()
                .any(|slot| !slot.used && slot.id.as_str() != "lastresort");
        if others_unused {
            disabled.disable(MoveId::new("lastresort").expect("a move"));
        }
        Ok(())
    }),
    ..Hooks::NONE
};
