//! No Guard: moves used by or aimed at its holder can't miss, and reach a Pokémon out of
//! reach.
//!
//! Showdown's `onAnyAccuracy`, at priority 0, run by the event runner as a move's accuracy
//! is checked (`accuracy.rs`): every active Pokémon's No Guard is asked about every move,
//! and makes it sure to hit if its holder uses the move or is its target. So two holders
//! of the same Speed tie, and their order is rolled, though it can't change anything.
//! A one-hit knockout move is asked too, though nothing else changes its accuracy.
//!
//! Its `onAnyInvulnerability`, at priority 1, run by the event runner as a move checks
//! whether its target is out of reach (`invulnerability.rs`), lets the move through if
//! its holder uses it or is its target, before the condition of a two-turn move such as
//! Bounce can make the target dodge it (`semi_invulnerable.rs`). Showdown doesn't shuffle that
//! event's ties, so two holders make no roll there.

use crate::accuracy::AccuracyCheck;
use crate::effects::Hooks;
use crate::invulnerability::{Invulnerability, Reach};
use crate::trace::Bearer;

pub(super) const HOOKS: Hooks = Hooks {
    any_accuracy: Some(AccuracyCheck {
        priority: 0,
        run: |_, holder, user, target, _| {
            Ok(matches!(holder, Bearer::Pokemon(holder) if holder == user || holder == target))
        },
    }),
    any_invulnerability: Some(Invulnerability {
        priority: 1,
        run: |_, holder, user, target, _| {
            let involved =
                matches!(holder, Bearer::Pokemon(holder) if holder == user || holder == target);
            Ok(involved.then_some(Reach::Reached))
        },
    }),
    ..Hooks::NONE
};
