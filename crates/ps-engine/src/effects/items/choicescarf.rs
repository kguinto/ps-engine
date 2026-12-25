//! Choice Scarf: raises its holder's Speed by half, as Showdown's `onModifySpe`
//! (`speed.rs`), and locks it into the first move it uses (`use_move.rs`,
//! `conditions/choicelock.rs`).
//!
//! As it starts, on coming in or being given, it ends its holder's lock
//! (`conditions/choicelock.rs`). Its check for Dynamax is for a mechanic Champions
//! doesn't have.

use crate::arithmetic::Modifier;
use crate::effects::Hooks;
use crate::speed::ModifySpe;

pub(super) const HOOKS: Hooks = Hooks {
    switch_in: Some(crate::conditions::choicelock::START),
    modify_spe: Some(ModifySpe {
        priority: 0,
        run: |_, _, speed| speed.chain(Modifier::ONE_AND_A_HALF),
    }),
    ..Hooks::NONE
};
