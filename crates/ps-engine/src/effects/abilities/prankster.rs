//! Prankster: raises the priority of its holder's status moves by 1, each time the
//! moves are put in order (`move_priority.rs`), with Showdown's `onModifyPriority`.
//!
//! A move it made faster doesn't affect a Dark-type foe, which Showdown checks
//! directly too (`hit_immunity.rs`).

use ps_data::MoveCategory;

use crate::effects::Hooks;
use crate::move_priority::ModifyPriority;

pub(super) const HOOKS: Hooks = Hooks {
    modify_priority: Some(ModifyPriority {
        priority: 0,
        run: |_, _, data, priority| (data.category == MoveCategory::Status).then_some(priority + 1),
    }),
    ..Hooks::NONE
};
