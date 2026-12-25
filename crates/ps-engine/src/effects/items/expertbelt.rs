//! Expert Belt: makes its holder's super-effective hits a fifth stronger (×4915/4096),
//! among the final modifiers to damage (`damage.rs`).

use crate::arithmetic::Modifier;
use crate::effects::{Hooks, ModifyDamage};

pub(super) const HOOKS: Hooks = Hooks {
    modify_damage: Some(ModifyDamage {
        priority: 0,
        run: |_, _, _, landed| Ok((landed.effectiveness > 0).then_some(Modifier::TYPE_BOOST)),
    }),
    ..Hooks::NONE
};
