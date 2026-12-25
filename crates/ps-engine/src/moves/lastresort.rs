//! Last Resort: an attack that works only once its user has used each of its other
//! moves. In Champions, from patch 2026.9.9, it also disables itself until then, or if
//! its user has no others.
//!
//! The disabling is Champions' own `onDisableMove` on the move, which Showdown runs for
//! each of a Pokémon's moves as the turn starts, alone, with `singleEvent`, after the
//! `DisableMove` event (`options/restrictions.rs`). The Showdown each earlier patch is
//! checked against doesn't have it.
//!
//! Its `onTry` fails it loudly, `-fail` and `[still]`, if its user knows fewer than two
//! moves, hasn't used one of its others since it came in, or doesn't know Last Resort at
//! all, as when Copycat calls it (`moves/copycat.rs`).

use super::AttackHooks;
use crate::effects::Hooks;
use crate::status_guards::Refusal;
use crate::{MoveId, PatchId};

pub(super) const HOOKS: AttackHooks = AttackHooks {
    try_use: Some(|battle, user| {
        let moves = battle.state.pokemon(user).moves();
        let known = moves.iter().any(|slot| slot.id.as_str() == "lastresort");
        let others_used = moves
            .iter()
            .all(|slot| slot.used || slot.id.as_str() == "lastresort");
        (moves.len() < 2 || !others_used || !known).then_some(Refusal::Loud)
    }),
    ..AttackHooks::NONE
};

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
