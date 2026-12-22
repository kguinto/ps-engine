//! Stall: its holder moves after others with the same priority (`turn.rs`).
//!
//! It has no moments of its own: it lowers the fraction of priority worked out when
//! choices are made.

use crate::effects::Hooks;

pub(super) const HOOKS: Hooks = Hooks::NONE;
