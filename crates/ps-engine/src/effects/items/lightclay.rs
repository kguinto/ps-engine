//! Light Clay: screens its holder puts up last 8 turns rather than 5.
//!
//! It has no code of its own in Showdown: each screen checks for it as it starts
//! (`moves/side_condition.rs`).

use crate::effects::Hooks;

pub(super) const HOOKS: Hooks = Hooks::NONE;
