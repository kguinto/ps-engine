//! Friend Guard: weakens attacks on its holder's allies by a quarter, but not on its
//! holder.
//!
//! One of the final modifiers (Showdown's `onAnyModifyDamage`, `damage.rs`). Mold
//! Breaker would ignore it, but isn't ported.

use crate::arithmetic::Modifier;
use crate::effects::{Hooks, ModifyDamage};

pub(super) const HOOKS: Hooks = Hooks {
    any_modify_damage: Some(ModifyDamage {
        priority: 0,
        run: |_, holder, hit, _| {
            let ally = holder
                .pokemon()
                .is_some_and(|holder| hit.target != holder && hit.target.side == holder.side);
            Ok(ally.then_some(Modifier::THREE_QUARTERS))
        },
    }),
    ..Hooks::NONE
};
