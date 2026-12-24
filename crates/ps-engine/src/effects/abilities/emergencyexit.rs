//! Emergency Exit: its holder leaves once its HP falls from above half to half or below.
//!
//! It has no moments of its own: Showdown runs its `EmergencyExit` event at set places,
//! which `emergency_exit.rs` checks, along with the switch it asks for.

use crate::effects::Hooks;

pub(super) const HOOKS: Hooks = Hooks::NONE;
