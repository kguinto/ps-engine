//! Minus: raises its holder's Special Attack by half when an ally on the field has Plus
//! or Minus.

use crate::effects::{Hooks, ModifyStat};

pub(super) const HOOKS: Hooks = Hooks {
    modify_spa: Some(ModifyStat {
        priority: 5,
        run: |battle, holder, _| Ok(super::plus_or_minus(battle, holder)),
    }),
    ..Hooks::NONE
};
