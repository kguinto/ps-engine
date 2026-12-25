//! Sniper: strengthens its holder's critical hits by half again, as a final modifier
//! (Showdown's `onModifyDamage`, `damage/final_modifiers.rs`).

use crate::arithmetic::Modifier;
use crate::effects::{Hooks, ModifyDamage};

pub(super) const HOOKS: Hooks = Hooks {
    modify_damage: Some(ModifyDamage {
        priority: 0,
        run: |_, _, _, landed| Ok(landed.crit.then_some(Modifier::ONE_AND_A_HALF)),
    }),
    ..Hooks::NONE
};
