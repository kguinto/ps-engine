//! Sand Veil: lowers the accuracy of moves aimed at its holder by 20% in a sandstorm
//! (`hit_steps.rs`), and keeps the sandstorm from hurting it: its `onImmunity`, which the
//! event runner runs (`status_immunity.rs`).
//!
//! Showdown's `onModifyAccuracy`, at priority -1. Mold Breaker would ignore it, but isn't
//! ported.

use crate::arithmetic::Modifier;
use crate::conditions::Weather;
use crate::effects::{Hooks, ModifyAccuracy};

pub(super) const HOOKS: Hooks = Hooks {
    modify_accuracy: Some(ModifyAccuracy {
        priority: -1,
        run: |battle, _, _, _| {
            let sand = battle.state.field().weather_is(Weather::Sandstorm);
            Ok(sand.then_some(Modifier::of(3277)))
        },
    }),
    immunity: Some(super::SANDSTORM_IMMUNITY),
    ..Hooks::NONE
};
