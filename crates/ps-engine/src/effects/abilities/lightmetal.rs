//! Light Metal: its holder weighs half as much, rounded down (`onModifyWeight`, at the
//! default priority 0, in `weight.rs`, which keeps the weight at least 1 hectogram).
//! It's breakable, so a move that ignores abilities ignores it on its target.

use crate::effects::Hooks;
use crate::weight::ModifyWeight;

pub(super) const HOOKS: Hooks = Hooks {
    modify_weight: Some(ModifyWeight {
        priority: 0,
        run: |weight| weight / 2,
    }),
    ..Hooks::NONE
};
