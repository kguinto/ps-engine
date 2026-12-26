//! The weather as effects see it: Showdown's `effectiveWeather`, which is no weather at
//! all while a Pokémon with Cloud Nine is on the field (`suppressingWeather`), and sun to
//! the effects of a move used by a Pokémon with Mega Sol.
//!
//! Every effect that reads the weather asks [`Battle::weather_in_effect`] or
//! [`Battle::effective_weather`], rather than the field: abilities such as Swift Swim,
//! and Blizzard, which asks the field's weather. A move's own effects and the weather's
//! own handlers ask [`Battle::weather_for_move`] instead: moves such as Thunder, and the
//! weather's changes to damage and to defending stats.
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
//! change it then runs can see, as Forecast does; the engine marks it only while that
//! change runs (`Battle::weather_suppression_ending`), since the holder has left the
//! field, fainted or lost the ability by the time anything else asks. Air Lock does the
//! same, and isn't in Champions.
//!
//! Showdown's `effectiveWeather` for a Pokémon is sun, whatever the weather, while the
//! Pokémon using a move (`activePokemon`) has Mega Sol, on the field and not suppressed,
//! and the effect running is a move, a weather or Mega Sol itself. That's whoever's
//! weather is asked, the move's user or its target, and even under Cloud Nine. So the
//! move's own effects see sun, as do the weather's handlers: rain's and a sandstorm's
//! then do nothing, as they ask for their own weather. Abilities' handlers, such as
//! Chlorophyll's, see the weather as it is. Where the move asks for a message, as
//! Moonlight does, and the weather in effect isn't sun, the Pokémon whose weather is
//! asked says `-activate|p1a: Meganium|ability: Mega Sol`
//! ([`Battle::weather_for_move_announced`]). Mega Sol's own change to damage is
//! `damage.rs`'s. Showdown's `effectiveWeather` also hides sun and rain from a Pokémon
//! holding Utility Umbrella, which isn't in Champions.

use crate::battle::Battle;
use crate::conditions::Weather;
use crate::{AbilityId, Arg, Effect, PokemonId};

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
    /// hasn't fainted, Gastro Acid doesn't suppress its ability, and the ability isn't
    /// ending.
    fn suppresses_weather(&self, id: PokemonId) -> bool {
        self.state.pokemon(id).ability().as_str() == "cloudnine"
            && !self.fainted(id)
            && !self.ability_suppressed(id)
            && self.weather_suppression_ending != Some(id)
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

    /// Whether the Pokémon using a move has Mega Sol, on the field and not suppressed, so
    /// that the move's own effects and the weather's handlers see sun.
    pub(crate) fn mega_sol_shines(&self) -> bool {
        self.active_move.is_some_and(|active| {
            self.ability_works(active.user, "megasol") && !self.fainted(active.user)
        })
    }

    /// The weather a move's own effects and the weather's own handlers see: sun while
    /// [`Battle::mega_sol_shines`], else the weather in effect. Showdown's
    /// `effectiveWeather` for a Pokémon, asked by a move or a weather.
    pub(crate) fn weather_for_move(&self) -> Option<Weather> {
        if self.mega_sol_shines() {
            Some(Weather::SunnyDay)
        } else {
            self.effective_weather()
        }
    }

    /// The same as [`Battle::weather_for_move`], asked with a message, as Moonlight asks
    /// for its user's weather: if Mega Sol shows sun where the weather in effect isn't
    /// sun, `pokemon`, whose weather is asked, says
    /// `-activate|p1a: Meganium|ability: Mega Sol`.
    pub(crate) fn weather_for_move_announced(&mut self, pokemon: PokemonId) -> Option<Weather> {
        if !self.mega_sol_shines() {
            return self.effective_weather();
        }
        if !self.weather_in_effect(Weather::SunnyDay) {
            let ability = AbilityId::new("megasol").expect("an ability");
            self.add_activate(pokemon, Arg::Effect(Effect::Ability(ability)));
        }
        Some(Weather::SunnyDay)
    }
}
