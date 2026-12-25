//! Growth: raises its user's Attack and Special Attack by 1 each, as its data says, or by
//! 2 each in harsh sunlight, as its code (`onModifyMove`) says.
//!
//! Its own `onModifyMove` runs as it's used, before its `move` line (`modify_move.rs`),
//! and changes the stat changes it will make (`Usable::boosts`), which are made as it
//! hits (`status_move.rs`). It asks for the weather as its user sees it, as a move's own
//! effect does: Cloud Nine hides the sun, and Mega Sol shows it, whatever the weather
//! (`effective_weather.rs`). Showdown also counts Desolate Land as sun, which isn't in
//! Champions.

use super::MoveHooks;
use crate::battle::Battle;
use crate::conditions::Weather;
use crate::effects::Hooks;
use crate::modify_move::ModifyMove;
use crate::moves::Usable;
use crate::trace::Bearer;
use crate::{BoostStat, PokemonId, StepError};

/// What it does on hitting beyond its data: nothing.
pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |_, _, _| Ok(true),
};

/// Its own handler in the `ModifyMove` event: 2 stages each in sun.
pub(super) const EVENTS: Hooks = Hooks {
    modify_move: Some(ModifyMove {
        priority: 0,
        run: sunlit,
    }),
    ..Hooks::NONE
};

/// Makes Growth raise Attack and Special Attack by 2 each if its user sees sun.
#[allow(clippy::unnecessary_wraps, reason = "every hook has this signature")]
fn sunlit(
    battle: &mut Battle<'_>,
    _: Bearer,
    _: PokemonId,
    _: Option<PokemonId>,
    usable: &mut Usable,
) -> Result<bool, StepError> {
    if battle.weather_for_move() == Some(Weather::SunnyDay) {
        usable.boosts = vec![(BoostStat::Atk, 2), (BoostStat::Spa, 2)];
    }
    Ok(true)
}
