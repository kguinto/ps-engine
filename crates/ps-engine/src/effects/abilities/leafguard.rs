//! Leaf Guard: in sun, its holder can't be given a status, or be made drowsy by Yawn.
//!
//! In sun it refuses every status as the abilities that keep one status off do
//! (`one_status.rs`, Showdown's `onSetStatus`), saying so only when the cause names a
//! status, as a status move does, so a side effect is kept off quietly. It refuses Yawn's
//! drowsiness (`onTryAddVolatile`), always saying so. Unlike those abilities, it doesn't
//! cure a status its holder has. Cloud Nine hides the sun from it
//! (`effective_weather.rs`); Showdown also asks whether its holder sees the sun, which
//! only Utility Umbrella, not in Champions, would change: Mega Sol shows sun only to
//! moves and weathers, not to an ability's handler.
//!
//! Mold Breaker gets past it (`broken_abilities.rs`).

use super::one_status;
use crate::conditions::Weather;
use crate::effects::Hooks;

pub(super) const HOOKS: Hooks = Hooks {
    set_status: Some(|battle, _, attempt| {
        if !battle.weather_in_effect(Weather::SunnyDay) {
            return Ok(None);
        }
        Ok(one_status::refuse(battle, attempt, ID, |_| true))
    }),
    try_add_volatile: Some(|battle, _, attempt| {
        if !battle.weather_in_effect(Weather::SunnyDay) {
            return Ok(None);
        }
        Ok(one_status::refuse_yawn(battle, attempt, ID))
    }),
    ..Hooks::NONE
};

const ID: &str = "leafguard";
