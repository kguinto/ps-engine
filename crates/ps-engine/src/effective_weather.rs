//! The weather as effects see it: Showdown's `effectiveWeather`, which is no weather at
//! all while a Pokémon with Cloud Nine is on the field (`suppressingWeather`).
//!
//! Every effect that reads the weather asks [`Battle::weather_in_effect`] or
//! [`Battle::effective_weather`], rather than the field: abilities such as Swift Swim,
//! moves such as Thunder, and the weather's own changes to damage and to defending stats.
//! The weather is still there, and still counts down and says so at the end of each turn,
//! but Showdown's event runner skips every handler a weather has (but its start, upkeep
//! and end), and every effect's `onWeather`, while it's suppressed: the event runner and
//! `conditions/weather.rs` ask [`Battle::suppressing_weather`] for those. Setting a
//! weather asks the field itself, since the same weather can't be set again even when
//! it's suppressed (`changes.rs`).
//!
//! A Cloud Nine holder suppresses the weather while it's on the field, hasn't fainted,
//! and its ability isn't suppressed by Gastro Acid. Showdown also marks its ability as
//! ending (`abilityState.ending`) as the ability's `End` runs, which only the weather
//! change it then announces could see, and nothing ported reacts to that; so the engine
//! keeps no mark. Air Lock does the same, and isn't in Champions. Showdown's
//! `effectiveWeather` for a Pokémon also hides sun and rain from one holding Utility
//! Umbrella, which isn't in Champions, and shows sun to the effects of a move used by a
//! Pokémon with Mega Sol, which isn't ported: a Pokémon with it stops the battle as it
//! comes in.

use crate::PokemonId;
use crate::battle::Battle;
use crate::conditions::Weather;

impl Battle<'_> {
    /// Whether a Pokémon with Cloud Nine on the field keeps the weather from doing
    /// anything: Showdown's `suppressingWeather`.
    pub(crate) fn suppressing_weather(&self) -> bool {
        self.state
            .active()
            .into_iter()
            .any(|(_, id)| self.suppresses_weather(id))
    }

    /// Whether a Pokémon on the field suppresses the weather: it has Cloud Nine, it
    /// hasn't fainted, and Gastro Acid doesn't suppress its ability.
    fn suppresses_weather(&self, id: PokemonId) -> bool {
        self.state.pokemon(id).ability().as_str() == "cloudnine"
            && !self.fainted(id)
            && !self.ability_suppressed(id)
    }

    /// The weather, unless it's suppressed: Showdown's `effectiveWeather`.
    pub(crate) fn effective_weather(&self) -> Option<Weather> {
        if self.suppressing_weather() {
            return None;
        }
        self.state.field().weather().map(|state| *state.condition())
    }

    /// Whether the weather in effect is this one: Showdown's `isWeather`.
    pub(crate) fn weather_in_effect(&self, weather: Weather) -> bool {
        self.effective_weather() == Some(weather)
    }
}
