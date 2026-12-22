//! Shadow Tag: foes next to its holder can't switch out, unless they have Shadow Tag
//! too or are Ghost types.
//!
//! It has no moments of its own: who is trapped is worked out as each turn starts
//! (`trapping.rs`), and a switch is refused while trapped (`turn_choice.rs`).

use crate::effects::Hooks;

pub(super) const HOOKS: Hooks = Hooks::NONE;
