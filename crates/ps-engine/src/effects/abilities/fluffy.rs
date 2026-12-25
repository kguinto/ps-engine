//! Fluffy: doubles the damage of Fire moves on its holder and halves that of contact
//! moves, as a final modifier (Showdown's `onSourceModifyDamage`,
//! `damage/final_modifiers.rs`). A Fire move that makes contact does normal damage.
//! Mold Breaker ignores it.

use crate::TypeName;
use crate::arithmetic::Modifier;
use crate::effects::{Hooks, ModifyDamage};
use ps_data::MoveFlag;

pub(super) const HOOKS: Hooks = Hooks {
    source_modify_damage: Some(ModifyDamage {
        priority: 0,
        run: |_, _, hit, _| {
            let fire = hit.kind() == Some(TypeName::Fire);
            let contact = super::flagged(hit, MoveFlag::Contact);
            // Showdown chains a multiplier of 1 when both or neither apply, which
            // changes nothing.
            Ok(match (fire, contact) {
                (true, false) => Some(Modifier::DOUBLE),
                (false, true) => Some(Modifier::HALF),
                _ => None,
            })
        },
    }),
    ..Hooks::NONE
};
