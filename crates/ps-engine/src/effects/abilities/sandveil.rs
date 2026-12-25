//! Sand Veil: lowers the accuracy of moves aimed at its holder by 20% in a sandstorm
//! (`hit_steps.rs`), and keeps the sandstorm from hurting it: its `onImmunity`, which the
//! event runner runs (`status_immunity.rs`).
//!
//! Showdown's `onModifyAccuracy`, at priority -1. Mold Breaker would ignore it, but isn't
//! ported.

use crate::arithmetic::Modifier;
use crate::conditions::Weather;
use crate::effects::{Hooks, ModifyAccuracy};
use crate::status_immunity::{Immunity, ImmunityTo};

pub(super) const HOOKS: Hooks = Hooks {
    modify_accuracy: Some(ModifyAccuracy {
        priority: -1,
        run: |battle, _, _, _| {
            let sand = battle.weather_in_effect(Weather::Sandstorm);
            Ok(sand.then_some(Modifier::of(3277)))
        },
    }),
    immunity: Some(SANDSTORM_IMMUNITY),
    ..Hooks::NONE
};

/// Sand Veil's, Sand Force's and Sand Rush's `onImmunity`: a sandstorm doesn't hurt their holder
/// (`status_immunity.rs`).
pub(super) const SANDSTORM_IMMUNITY: Immunity = Immunity {
    priority: 0,
    run: |_, _, _, to| to == ImmunityTo::Sandstorm,
};
