//! Overgrow: strengthens its holder's Grass moves by half once it's down to a third of
//! its HP or less.

use crate::TypeName;
use crate::effects::{Hooks, ModifyAttack};

pub(super) const HOOKS: Hooks = Hooks {
    modify_attack: Some(ModifyAttack {
        priority: super::PINCH_PRIORITY,
        run: |battle, holder, hit| super::pinch(battle, holder, hit, TypeName::Grass),
    }),
    ..Hooks::NONE
};
