//! Prankster: raises the priority of its holder's status moves by 1 (`moves.rs`).
//!
//! It has no moments of its own: priority is worked out whenever moves are put in
//! order. A move it made faster doesn't affect a Dark-type foe, which isn't ported, so
//! the battle stops there (`use_move.rs`).

use crate::effects::Hooks;

pub(super) const HOOKS: Hooks = Hooks::NONE;
