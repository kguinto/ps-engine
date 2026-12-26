//! Forecast: Castform takes the forme of the weather while it's on the field: Sunny in
//! the sun, Rainy in the rain and Snowy in snow, and its plain forme in a sandstorm or
//! with no weather.
//!
//! It checks as its holder comes in, at priority -2 (Showdown's `onStart`, run as
//! `singleEvent('WeatherChange')`), and whenever everyone on the field reacts to the
//! weather changing (`onWeatherChange`, `conditions/weather_change.rs`): as a weather
//! starts or runs out, and as Cloud Nine starts or stops suppressing it. It sees the
//! weather in effect (`effective_weather.rs`), so under Cloud Nine Castform goes back to
//! its plain forme. A forme other than the one it has is taken for while it's on the field
//! (`forme_change.rs`), saying
//! `-formechange|p1a: Castform|Castform-Sunny|[msg]|[from] ability: Forecast`, with the
//! forme's type; it keeps its ability, and leaving the field takes it back to its plain
//! forme. A Pokémon that isn't a Castform keeps its forme, and so does one that has
//! transformed (`transform.rs`), even into a Castform. Showdown's `effectiveWeather` would
//! hide the sun and rain from a holder of Utility Umbrella, which Champions doesn't have,
//! and its Mega Sol check doesn't apply, as the effect asking is the ability.

use crate::battle::Battle;
use crate::conditions::Weather;
use crate::effects::{Hook, Hooks};
use crate::{
    AbilityId, Arg, Effect, FormeLasts, PokemonId, SpeciesId, StepError, Tag, forme_change,
};

pub(super) const HOOKS: Hooks = Hooks {
    switch_in: Some(Hook {
        priority: -2,
        run: follow_weather,
    }),
    weather_change: Some(Hook {
        priority: 0,
        run: follow_weather,
    }),
    ..Hooks::NONE
};

/// Takes the forme of the weather in effect, if the holder is a Castform on the field
/// that doesn't have it already.
fn follow_weather(battle: &mut Battle<'_>, holder: PokemonId) -> Result<(), StepError> {
    let pokemon = battle.state.pokemon(holder);
    let data = battle.patch.pokedex[pokemon.species().data_id()];
    if data.base_species.as_deref().unwrap_or(&data.name) != "Castform" || pokemon.transformed() {
        return Ok(());
    }
    let wanted = match battle.effective_weather() {
        Some(Weather::SunnyDay) => "castformsunny",
        Some(Weather::RainDance) => "castformrainy",
        Some(Weather::Snowscape) => "castformsnowy",
        Some(Weather::Sandstorm) | None => "castform",
    };
    if pokemon.species().as_str() == wanted || battle.state.position(holder).is_none() {
        return Ok(());
    }
    let forme = SpeciesId::new(wanted).expect("Castform's formes exist");
    let forecast = Effect::Ability(AbilityId::new("forecast").expect("an ability"));
    forme_change::change_forme_saying(
        battle,
        holder,
        forme,
        Some(forecast),
        FormeLasts::WhileOnField,
        Arg::Tag(Tag::Msg, None),
    )
}
