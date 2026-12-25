//! Wide Lens: raises the accuracy of its holder's moves by a tenth (×4505/4096), before
//! stat stages (`hit_steps.rs`).

use crate::arithmetic::Modifier;
use crate::effects::{Hooks, ModifyAccuracy};

pub(super) const HOOKS: Hooks = Hooks {
    source_modify_accuracy: Some(ModifyAccuracy {
        priority: -2,
        run: |_, _, _, _| Ok(Some(Modifier::of(4505))),
    }),
    ..Hooks::NONE
};
