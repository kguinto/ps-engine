//! Marvel Scale: raises its holder's Defense by half while it has a status condition.
//!
//! Showdown's priority for it is 6, after the weather's change to Defense. Mold Breaker
//! would ignore it, but isn't ported.

use crate::arithmetic::Modifier;
use crate::effects::{Hooks, ModifyStat};

pub(super) const HOOKS: Hooks = Hooks {
    modify_defense: Some(ModifyStat {
        priority: 6,
        run: |battle, holder, _| {
            let status = battle.state.pokemon(holder).status();
            Ok(status.is_some().then_some(Modifier::ONE_AND_A_HALF))
        },
    }),
    ..Hooks::NONE
};
