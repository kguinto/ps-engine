//! Choice Specs: raises its holder's Special Attack by half as it attacks, and locks it
//! into the first move it uses (`use_move.rs`, `conditions/choicelock.rs`), as Choice
//! Scarf does.
//!
//! Showdown also clears the lock as its holder comes in; a Pokémon loses its conditions
//! as it leaves the field anyway (`Pokemon::leave_field`).

use crate::arithmetic::Modifier;
use crate::effects::{Hooks, ModifyStat};

pub(super) const HOOKS: Hooks = Hooks {
    modify_spa: Some(ModifyStat {
        priority: 1,
        run: |_, _, _| Ok(Some(Modifier::ONE_AND_A_HALF)),
    }),
    ..Hooks::NONE
};
