//! Bright Powder: lowers the accuracy of moves aimed at its holder by a tenth
//! (×3686/4096), before stat stages (`hit_steps.rs`).

use crate::arithmetic::Modifier;
use crate::effects::{Hooks, ModifyAccuracy};

pub(super) const HOOKS: Hooks = Hooks {
    modify_accuracy: Some(ModifyAccuracy {
        priority: -2,
        run: |_, _, _, _| Ok(Some(Modifier::of(3686))),
    }),
    ..Hooks::NONE
};
