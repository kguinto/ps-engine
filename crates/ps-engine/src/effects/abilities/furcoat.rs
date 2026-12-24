//! Fur Coat: doubles its holder's Defense when it's hit.
//!
//! Showdown's priority for it is 6, after the weather's change to Defense. Mold Breaker
//! would ignore it, but isn't ported.

use crate::arithmetic::Modifier;
use crate::effects::{Hooks, ModifyStat};

pub(super) const HOOKS: Hooks = Hooks {
    modify_defense: Some(ModifyStat {
        priority: 6,
        run: |_, _, _| Ok(Some(Modifier::DOUBLE)),
    }),
    ..Hooks::NONE
};
