//! Aura Guard: halves the damage of contact moves on its holder, as a final modifier
//! (Showdown's `onSourceModifyDamage`, `damage/final_modifiers.rs`). Mold Breaker
//! ignores it.

use crate::arithmetic::Modifier;
use crate::effects::{Hooks, ModifyDamage};
use ps_data::MoveFlag;

pub(super) const HOOKS: Hooks = Hooks {
    source_modify_damage: Some(ModifyDamage {
        priority: 0,
        run: |_, _, hit, _| Ok(super::flagged(hit, MoveFlag::Contact).then_some(Modifier::HALF)),
    }),
    ..Hooks::NONE
};
