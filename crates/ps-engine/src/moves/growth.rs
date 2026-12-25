//! Growth: raises its user's Attack and Special Attack by 1 each, as its data says, or by
//! 2 each in harsh sunlight, as its code (`onModifyMove`) says.
//!
//! The sunlit version isn't ported: Growth in harsh sunlight stops the battle, unless
//! Cloud Nine hides the sun (`effective_weather.rs`). Showdown asks for the weather as
//! its user sees it, which Utility Umbrella and Mega Sol also change; neither is in a
//! battle the engine plays. It also counts Desolate Land as sun, which isn't in
//! Champions.
//!
//! The stat changes are made from the move's data before this runs (`use_move.rs`), but
//! a step that stops leaves no state behind, so that doesn't matter.

use std::borrow::Cow;

use super::MoveHooks;
use crate::StepError;
use crate::conditions::Weather;

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, _, _| {
        if battle.weather_in_effect(Weather::SunnyDay) {
            return Err(StepError::Unported(Cow::Borrowed(
                "Growth in harsh sunlight",
            )));
        }
        Ok(true)
    },
};
