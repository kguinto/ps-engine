//! The moves that set a weather: Rain Dance, Sunny Day, Sandstorm and Snowscape.
//!
//! Showdown has no code for them: their data names the weather, which Showdown's
//! `moveHit` sets with `setWeather` (`changes.rs`). It lasts 5 turns, or 8 if the user
//! holds the weather's rock (Damp Rock, Heat Rock, Smooth Rock or Icy Rock), replaces any
//! other weather, and is said as `-weather|RainDance`, without naming the move. The move
//! fails if the same weather is there already, even while Cloud Nine suppresses it.
//! What the weathers do is in `conditions/weather.rs`, and Cloud Nine's suppression in
//! `effective_weather.rs`.

use super::MoveHooks;
use crate::battle::Battle;
use crate::conditions::{ConditionKind, Weather};
use crate::moves::HitOutcome;
use crate::{Effect, MoveId, PokemonId, StepError};

/// Rain Dance's.
pub(super) const RAIN_DANCE: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| set(battle, user, Weather::RainDance).map(HitOutcome::from),
};

/// Sunny Day's.
pub(super) const SUNNY_DAY: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| set(battle, user, Weather::SunnyDay).map(HitOutcome::from),
};

/// Sandstorm's.
pub(super) const SANDSTORM: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| set(battle, user, Weather::Sandstorm).map(HitOutcome::from),
};

/// Snowscape's.
pub(super) const SNOWSCAPE: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| set(battle, user, Weather::Snowscape).map(HitOutcome::from),
};

/// Sets the weather, from the move of the same name, and says whether it did.
fn set(battle: &mut Battle<'_>, user: PokemonId, weather: Weather) -> Result<bool, StepError> {
    let id = MoveId::new(weather.id()).expect("each weather is named for its move");
    battle.set_weather(weather, user, Effect::Move(id))
}
