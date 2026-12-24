//! Overgrow: strengthens its holder's Grass moves by half once it's down to a third of
//! its HP or less.

use crate::TypeName;
use crate::effects::{Hooks, ModifyStat};

pub(super) const HOOKS: Hooks = Hooks {
    modify_atk: Some(PINCH),
    modify_spa: Some(PINCH),
    ..Hooks::NONE
};

const PINCH: ModifyStat = ModifyStat {
    priority: super::PINCH_PRIORITY,
    run: |battle, holder, hit| Ok(super::pinch(battle, holder, hit, TypeName::Grass)),
};
