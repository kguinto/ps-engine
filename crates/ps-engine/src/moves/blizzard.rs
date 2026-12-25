//! Blizzard: can't miss in snow.
//!
//! Showdown changes its accuracy (`onModifyMove`) before anything else changes accuracy,
//! as Thunder's. It also counts hail, which Champions doesn't have. Cloud Nine hides the
//! snow from it (`effective_weather.rs`).

use ps_data::Accuracy;

use super::AttackHooks;
use crate::conditions::Weather;

pub(super) const HOOKS: AttackHooks = AttackHooks {
    accuracy: Some(|battle, _, _| {
        battle
            .weather_in_effect(Weather::Snowscape)
            .then_some(Accuracy::AlwaysHits)
    }),
    ..AttackHooks::NONE
};
