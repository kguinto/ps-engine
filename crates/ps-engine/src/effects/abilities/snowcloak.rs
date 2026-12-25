//! Snow Cloak: lowers the accuracy of moves aimed at its holder by 20% in snow
//! (`hit_steps.rs`).
//!
//! Showdown's `onModifyAccuracy`, at priority -1. It also keeps hail off its holder, but
//! there's no hail in Champions. Mold Breaker would ignore it, but isn't ported.

use crate::arithmetic::Modifier;
use crate::conditions::Weather;
use crate::effects::{Hooks, ModifyAccuracy};

pub(super) const HOOKS: Hooks = Hooks {
    modify_accuracy: Some(ModifyAccuracy {
        priority: -1,
        run: |battle, _, _, _| {
            let snowing = battle.state.field().weather_is(Weather::Snowscape);
            Ok(snowing.then_some(Modifier::of(3277)))
        },
    }),
    ..Hooks::NONE
};
