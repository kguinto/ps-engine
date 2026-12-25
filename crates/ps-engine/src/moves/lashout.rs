//! Lash Out: twice as strong when its user's stats have been lowered this turn.
//!
//! Its own `onBasePower` doubles it, sorted with the user's other handlers in the
//! `BasePower` event (`damage/base_power.rs`), when Showdown's `statsLoweredThisTurn`
//! is set: a change to the user's stats this turn that moved any stat asked to lower one
//! (`stat_changes.rs`, `turn_history.rs`).

use crate::arithmetic::Modifier;
use crate::effects::{BasePower, Hooks};

/// Its own handler in the `BasePower` event.
pub(crate) const EVENTS: Hooks = Hooks {
    base_power: Some(BasePower {
        priority: 0,
        run: |battle, _, hit, _| {
            let lowered = battle.state.pokemon(hit.user).turn_history().stats_lowered;
            Ok(lowered.then_some(Modifier::DOUBLE))
        },
    }),
    ..Hooks::NONE
};
