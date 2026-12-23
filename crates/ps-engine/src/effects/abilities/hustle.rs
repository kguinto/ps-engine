//! Hustle: raises its holder's Attack by half, but its physical moves are 20% less
//! accurate.
//!
//! Showdown's `onModifyAtk` at priority 5, and `onSourceModifyAccuracy` at priority -1
//! for physical moves (`hit_steps.rs`).

use ps_data::MoveCategory;

use crate::effects::{Hooks, ModifyAccuracy, ModifyStat};
use crate::modifier::Modifier;

pub(super) const HOOKS: Hooks = Hooks {
    modify_atk: Some(ModifyStat {
        priority: 5,
        run: |_, _, _| Some(Modifier::ONE_AND_A_HALF),
    }),
    source_modify_accuracy: Some(ModifyAccuracy {
        priority: -1,
        run: |_, _, usable| {
            (usable.data.category == MoveCategory::Physical).then_some(Modifier::of(3277))
        },
    }),
    ..Hooks::NONE
};
