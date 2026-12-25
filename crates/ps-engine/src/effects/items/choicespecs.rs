//! Choice Specs: raises its holder's Special Attack by half as it attacks, and locks it
//! into the first move it uses (`use_move.rs`, `conditions/choicelock.rs`), as Choice
//! Scarf does.
//!
//! As it starts, on coming in or being given, it ends its holder's lock
//! (`conditions/choicelock.rs`).

use crate::arithmetic::Modifier;
use crate::effects::{Hooks, ModifyStat};

pub(super) const HOOKS: Hooks = Hooks {
    switch_in: Some(crate::conditions::choicelock::START),
    modify_spa: Some(ModifyStat {
        priority: 1,
        run: |_, _, _| Ok(Some(Modifier::ONE_AND_A_HALF)),
    }),
    ..Hooks::NONE
};
