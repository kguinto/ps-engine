//! What some two-turn moves do on their first turn besides charging (`two_turn.rs`): a
//! stat raise, and the weather that lets them strike at once. Both come from the moves'
//! own `onTryMove`, just after their `-prepare` line.
//!
//! Meteor Beam and Electro Shot raise their user's Special Attack by one stage
//! (`-boost|p1a: Archaludon|spa|1`), as a plain move's raise, before anything else.
//!
//! Solar Beam and Solar Blade strike at once in sun, and Electro Shot in rain, after its
//! raise: the `move` line gets `[still]`, which hides its target, an `-anim` line for the
//! move against its target follows, as Showdown's `addMove`, and the move goes on as any
//! other, with no condition started, so its user isn't locked into it. The weather is the
//! one the move's own effects see (`effective_weather.rs`): none under Cloud Nine, and sun
//! for a user with Mega Sol. Solar Beam and Solar Blade ask for theirs with a message,
//! so a user with Mega Sol says `-activate|p1a: Meganium|ability: Mega Sol` first, unless
//! it's sunny already; Electro Shot's asks with none, and sees no rain then. Before
//! 2026.9.9, Showdown's `effectiveWeather` leaves Mega Sol out for Electro Shot, so it
//! sees the weather in effect, and strikes at once in rain. Showdown also counts the
//! primal weathers, which aren't in Champions.
//!
//! Whether a move is about to charge rather than strike also decides, before 2026.9.9,
//! whether a foe's Follow Me or an ability can draw it in doubles ([`will_charge`],
//! `move_drawing.rs`).

use ps_data::MoveFlag;

use crate::battle::Battle;
use crate::conditions::Weather;
use crate::two_turn::TwoTurnMove;
use crate::{BoostStat, Effect, MoveId, PatchId, PokemonId, StepError};

/// Raises the user's Special Attack for Meteor Beam and Electro Shot, as they charge.
///
/// # Errors
///
/// If a handler for the raise returns one.
pub(crate) fn raise(battle: &mut Battle<'_>, user: PokemonId, id: MoveId) -> Result<(), StepError> {
    if matches!(id.as_str(), "meteorbeam" | "electroshot") {
        let effect = Effect::Move(id);
        battle.boost(user, &[(BoostStat::Spa, 1)], Some(user), effect, false)?;
    }
    Ok(())
}

/// Whether the weather lets the move strike at once: sun for Solar Beam and Solar Blade,
/// rain for Electro Shot.
pub(crate) fn weather_skips(battle: &mut Battle<'_>, user: PokemonId, id: MoveId) -> bool {
    match id.as_str() {
        "solarbeam" | "solarblade" => {
            battle.weather_for_move_announced(user) == Some(Weather::SunnyDay)
        }
        "electroshot" if battle.state.patch() < MEGA_SOL_FOR_ELECTRO_SHOT_FROM => {
            battle.effective_weather() == Some(Weather::RainDance)
        }
        "electroshot" => battle.weather_for_move() == Some(Weather::RainDance),
        _ => false,
    }
}

/// The first patch whose Showdown lets Mega Sol show sun to Electro Shot.
const MEGA_SOL_FOR_ELECTRO_SHOT_FROM: PatchId = PatchId {
    year: 2026,
    month: 9,
    day: 9,
};

/// Whether `user` is about to charge with the move `id` rather than strike with it, as
/// Showdown's `getMoveTargets` works it out before 2026.9.9 (`isCharging`): a move that
/// charges, with no `twoturnmove` started last turn, and no weather to strike in at once.
/// It asks for the weather without a message, and, as Showdown's `effectiveWeather`
/// does, leaves Mega Sol out for Electro Shot, so only rain lets Electro Shot strike.
pub(crate) fn will_charge(battle: &Battle<'_>, user: PokemonId, id: MoveId) -> bool {
    let data = battle.patch.moves[id.as_str()];
    if !data.flags.contains(&MoveFlag::Charge)
        || battle
            .state
            .pokemon(user)
            .volatiles()
            .get::<TwoTurnMove>()
            .is_some()
    {
        return false;
    }
    match id.as_str() {
        "solarbeam" | "solarblade" => battle.weather_for_move() != Some(Weather::SunnyDay),
        "electroshot" => battle.effective_weather() != Some(Weather::RainDance),
        _ => true,
    }
}
