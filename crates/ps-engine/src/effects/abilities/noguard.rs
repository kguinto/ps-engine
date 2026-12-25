//! No Guard: moves used by or aimed at its holder can't miss.
//!
//! Showdown's `onAnyAccuracy`, at priority 0, run by the event runner as a move's accuracy
//! is checked (`accuracy.rs`): every active Pokémon's No Guard is asked about every move,
//! and makes it sure to hit if its holder uses the move or is its target. So two holders
//! of the same Speed tie, and their order is rolled, though it can't change anything.
//! A one-hit knockout move is asked too, though nothing else changes its accuracy.
//!
//! Its `onAnyInvulnerability`, which lets a move reach a holder in the air or out of
//! reach, or reach anyone from a holder, isn't ported yet (`two_turn.rs`).

use crate::accuracy::AnyAccuracy;
use crate::effects::Hooks;
use crate::trace::Bearer;

pub(super) const HOOKS: Hooks = Hooks {
    any_accuracy: Some(AnyAccuracy {
        priority: 0,
        run: |_, holder, user, target| {
            Ok(matches!(holder, Bearer::Pokemon(holder) if holder == user || holder == target))
        },
    }),
    ..Hooks::NONE
};
