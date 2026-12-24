//! Choice Scarf: raises its holder's Speed by half (`speed.rs`), and locks it into the
//! first move it uses (`use_move.rs`, `conditions/choicelock.rs`).
//!
//! It has no moments of its own. Showdown also clears the lock when its holder comes
//! in, and a Pokémon can only come in at the start of a battle so far, before any lock.

use crate::effects::Hooks;

pub(super) const HOOKS: Hooks = Hooks::NONE;
