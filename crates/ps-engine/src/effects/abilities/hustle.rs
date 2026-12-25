//! Hustle: raises its holder's Attack by half, but its physical moves are 20% less
//! accurate.
//!
//! The Attack is changed straight away, not chained with other effects' multipliers, as
//! Showdown's `onModifyAtk` returns `this.modify(atk, 1.5)`: `damage.rs` applies it
//! before the others. The accuracy is Showdown's `onSourceModifyAccuracy` at priority -1
//! for physical moves (`hit_steps.rs`).

use ps_data::MoveCategory;

use crate::arithmetic::Modifier;
use crate::effects::{Hooks, ModifyAccuracy};

pub(super) const HOOKS: Hooks = Hooks {
    source_modify_accuracy: Some(ModifyAccuracy {
        priority: -1,
        run: |_, _, usable, _| {
            Ok((usable.data.category == MoveCategory::Physical).then_some(Modifier::of(3277)))
        },
    }),
    ..Hooks::NONE
};
