//! Quick Claw: sometimes lets its holder move before others with the same priority
//! (`turn.rs`).
//!
//! It has no moments of its own: it rolls when choices are made, for each move.

use crate::effects::Hooks;

pub(super) const HOOKS: Hooks = Hooks::NONE;
