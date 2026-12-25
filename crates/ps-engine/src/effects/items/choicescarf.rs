//! Choice Scarf: raises its holder's Speed by half, as Showdown's `onModifySpe`
//! (`speed.rs`), and locks it into the first move it uses (`use_move.rs`,
//! `conditions/choicelock.rs`).
//!
//! Showdown also clears the lock when its holder comes in, and a Pokémon can only come
//! in at the start of a battle so far, before any lock. Its check for Dynamax is for a
//! mechanic Champions doesn't have.

use crate::arithmetic::Modifier;
use crate::effects::Hooks;
use crate::speed::ModifySpe;

pub(super) const HOOKS: Hooks = Hooks {
    modify_spe: Some(ModifySpe {
        priority: 0,
        run: |_, _, speed| speed.chain(Modifier::ONE_AND_A_HALF),
    }),
    ..Hooks::NONE
};
