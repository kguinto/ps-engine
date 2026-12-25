//! Compound Eyes: raises the accuracy of its holder's moves by 30% (`hit_steps.rs`).
//!
//! Showdown's `onSourceModifyAccuracy`, at priority -1. It doesn't change a one-hit
//! knockout move's, which ignores changes to accuracy, or a move's that can't miss.

use crate::arithmetic::Modifier;
use crate::effects::{Hooks, ModifyAccuracy};

pub(super) const HOOKS: Hooks = Hooks {
    source_modify_accuracy: Some(ModifyAccuracy {
        priority: -1,
        run: |_, _, _, _| Ok(Some(Modifier::of(5325))),
    }),
    ..Hooks::NONE
};
