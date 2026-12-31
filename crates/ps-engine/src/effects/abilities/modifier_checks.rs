//! Not an ability: the checks that the abilities which multiply a stat or a move's power
//! under a condition share, such as Blaze's pinch, Iron Fist's punching moves, Plus's
//! partner and Chlorophyll's sun. Each ability's file gives the multiplier and Showdown's
//! priority, and asks here whether it applies.

use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::conditions::Weather;
use crate::damage::Hit;
use crate::{PokemonId, TypeName};
use ps_data::MoveFlag;

/// The boost of the pinch abilities, such as Blaze: half again to moves of one type once
/// the holder is down to a third of its HP or less. Showdown's priority for it is 5, for
/// both Attack and Special Attack.
pub(super) fn pinch(
    battle: &Battle<'_>,
    holder: PokemonId,
    hit: &Hit<'_>,
    kind: TypeName,
) -> Option<Modifier> {
    let pokemon = battle.state.pokemon(holder);
    // Showdown: hp <= maxhp / 3, in floating point.
    let low = u32::from(pokemon.hp()) * 3 <= u32::from(pokemon.stats().hp);
    (hit.kind() == Some(kind) && low).then_some(Modifier::ONE_AND_A_HALF)
}

/// Showdown's priority for the pinch abilities.
pub(super) const PINCH_PRIORITY: i8 = 5;

/// Whether a hit's move has a flag in its data, as Showdown's `move.flags`.
pub(super) fn flagged(hit: &Hit<'_>, flag: MoveFlag) -> bool {
    hit.usable.data.flags.contains(&flag)
}

/// The boost of Plus and Minus: half again to their holder's Special Attack while an
/// ally on the field has either, at priority 5. Showdown's `allies` leaves out the
/// holder and those with no HP left.
pub(super) fn plus_or_minus(battle: &Battle<'_>, holder: PokemonId) -> Option<Modifier> {
    let partner = battle.with_hp_left(holder.side).into_iter().any(|ally| {
        ally != holder && (battle.has_ability(ally, "plus") || battle.has_ability(ally, "minus"))
    });
    partner.then_some(Modifier::ONE_AND_A_HALF)
}

/// Whether it's sunny, for Chlorophyll, Solar Power and Harvest. Showdown asks the holder's
/// `effectiveWeather`, which Cloud Nine changes (`effective_weather.rs`), and Utility
/// Umbrella, which isn't in Champions.
pub(super) fn sunny(battle: &Battle<'_>) -> bool {
    battle.weather_in_effect(Weather::SunnyDay)
}
