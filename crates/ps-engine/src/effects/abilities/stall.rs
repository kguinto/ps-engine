//! Stall: its holder moves after others with the same priority.
//!
//! Showdown's `onFractionalPriority` is the number -0.1 rather than a function, so it
//! answers for every move, a recharge included, as choices are made
//! (`move_priority.rs`). It has priority 0, ahead of Quick Claw's.

use crate::effects::Hooks;
use crate::move_priority::FractionalPriority;

pub(super) const HOOKS: Hooks = Hooks {
    fractional_priority: Some(FractionalPriority {
        priority: 0,
        run: |_, _, _, _| Ok(Some(-1)),
    }),
    ..Hooks::NONE
};
