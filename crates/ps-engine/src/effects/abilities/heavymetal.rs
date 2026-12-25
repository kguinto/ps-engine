//! Heavy Metal: its holder weighs twice as much (`onModifyWeight`, at priority 1, in
//! `weight.rs`). It's breakable, so a move that ignores abilities ignores it on its
//! target.

use crate::effects::Hooks;
use crate::weight::ModifyWeight;

pub(super) const HOOKS: Hooks = Hooks {
    modify_weight: Some(ModifyWeight {
        priority: 1,
        run: |weight| weight * 2,
    }),
    ..Hooks::NONE
};
