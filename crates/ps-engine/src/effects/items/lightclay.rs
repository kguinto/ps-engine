//! Light Clay: screens its holder puts up last 8 turns rather than 5.
//!
//! It has no code of its own in Showdown: Reflect and Light Screen check for it as they
//! start (`moves/reflect.rs`). Aurora Veil does too, which isn't ported.

use crate::effects::Hooks;

pub(super) const HOOKS: Hooks = Hooks::NONE;
