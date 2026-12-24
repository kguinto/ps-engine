//! Solid Rock: weakens super-effective attacks on its holder by a quarter.
//!
//! One of the final modifiers (Showdown's `onSourceModifyDamage`, `damage.rs`). Mold
//! Breaker would ignore it, but isn't ported.

use crate::arithmetic::Modifier;
use crate::effects::{Hooks, ModifyDamage};

pub(super) const HOOKS: Hooks = Hooks {
    source_modify_damage: Some(ModifyDamage {
        priority: 0,
        run: |_, _, _, landed| Ok((landed.effectiveness > 0).then_some(Modifier::THREE_QUARTERS)),
    }),
    ..Hooks::NONE
};
