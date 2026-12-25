//! Pure Power: doubles its holder's Attack when it attacks.

use crate::arithmetic::Modifier;
use crate::effects::{Hooks, ModifyStat};

pub(super) const HOOKS: Hooks = Hooks {
    modify_atk: Some(ModifyStat {
        priority: 5,
        run: |_, _, _| Ok(Some(Modifier::DOUBLE)),
    }),
    ..Hooks::NONE
};
