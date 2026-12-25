//! Filter: weakens super-effective attacks on its holder by a quarter, as a final
//! modifier (Showdown's `onSourceModifyDamage`, `damage/final_modifiers.rs`). Mold
//! Breaker ignores it.

use crate::arithmetic::Modifier;
use crate::effects::{Hooks, ModifyDamage};

pub(super) const HOOKS: Hooks = Hooks {
    source_modify_damage: Some(ModifyDamage {
        priority: 0,
        run: |_, _, _, landed| Ok((landed.effectiveness > 0).then_some(Modifier::THREE_QUARTERS)),
    }),
    ..Hooks::NONE
};
