//! Sand Veil: lowers the accuracy of moves aimed at its holder by 20% in a sandstorm
//! (`hit_steps.rs`), and keeps the sandstorm from hurting it (`field_countdown.rs`).
//!
//! Showdown's `onModifyAccuracy`, at priority -1. Mold Breaker would ignore it, but isn't
//! ported.

use crate::ConditionId;
use crate::effects::{Hooks, ModifyAccuracy};
use crate::modifier::Modifier;

pub(super) const HOOKS: Hooks = Hooks {
    modify_accuracy: Some(ModifyAccuracy {
        priority: -1,
        run: |battle, _| {
            let sandstorm = ConditionId::new("sandstorm").expect("a condition");
            let sand = battle.state.weather().is_some_and(|w| w.id == sandstorm);
            sand.then_some(Modifier::of(3277))
        },
    }),
    ..Hooks::NONE
};
