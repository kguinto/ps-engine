//! Growth: raises its user's Attack and Special Attack by 1 each, as its data says, or by
//! 2 each in harsh sunlight, as its code (`onModifyMove`) says.
//!
//! The sunlit version isn't ported: Growth in harsh sunlight stops the battle. Showdown
//! asks for the weather as its user sees it, which Utility Umbrella, Mega Sol, Cloud
//! Nine and Air Lock change; none of those is ported, so none can be on the field. It
//! also counts Desolate Land as sun, which isn't ported either.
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
        if battle.state.field().weather_is(Weather::SunnyDay) {
            return Err(StepError::Unported(Cow::Borrowed(
                "Growth in harsh sunlight",
            )));
        }
        Ok(true)
    },
};
