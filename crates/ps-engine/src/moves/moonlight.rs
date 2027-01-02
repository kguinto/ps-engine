//! Moonlight, Morning Sun and Synthesis: each heals its user by half its maximum HP, two
//! thirds in sun, or a quarter in rain, a sandstorm or snow.
//!
//! Showdown's `onHit` works the share out with `modify` (0.667 is 2732/4096, rounded
//! halves down), then heals by it, which names no cause (`changes.rs`). At full HP it
//! heals nothing and says `-fail|p1a: Clefable|heal`, but the move isn't said to have
//! failed (`NOT_FAIL`), so nothing more is written. Cloud Nine hides the weather, and
//! Mega Sol shows sun whatever the weather, saying so first if the weather in effect
//! isn't sun, as Showdown asks for the weather with a message here
//! (`effective_weather.rs`). Showdown also counts hail and the strong weathers, which
//! Champions doesn't have.

use super::MoveHooks;
use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::conditions::Weather;
use crate::moves::HitOutcome;
use crate::{Arg, Effect, LineKind, MoveId, PokemonId, StepError};

/// Moonlight's.
pub(super) const MOONLIGHT: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| heal(battle, user, "moonlight").map(HitOutcome::from),
};

/// Morning Sun's.
pub(super) const MORNING_SUN: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| heal(battle, user, "morningsun").map(HitOutcome::from),
};

/// Synthesis's.
pub(super) const SYNTHESIS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| heal(battle, user, "synthesis").map(HitOutcome::from),
};

/// Heals the user by its share for the weather, or says it couldn't. Either way the move
/// isn't said to have failed.
fn heal(battle: &mut Battle<'_>, user: PokemonId, id: &str) -> Result<bool, StepError> {
    let share = match battle.weather_for_move_announced(user) {
        None => Modifier::HALF,
        Some(Weather::SunnyDay) => Modifier::of(2732),
        Some(Weather::RainDance | Weather::Sandstorm | Weather::Snowscape) => Modifier::of(1024),
    };
    let max = u32::from(battle.state.pokemon(user).stats().hp);
    let effect = Effect::Move(MoveId::new(id).expect("a move"));
    if battle.heal(user, share.apply(max), (effect, user))? == 0 {
        let args = vec![battle.pokemon_arg(user), Arg::Text("heal".into())];
        battle.add(LineKind::Fail, args);
    }
    Ok(true)
}
