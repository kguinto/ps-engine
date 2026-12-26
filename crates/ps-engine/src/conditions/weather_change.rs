//! The `WeatherChange` event: everyone on the field reacts to the weather changing, as
//! Forecast changes Castform's forme (`effects/abilities/forecast.rs`).
//!
//! Showdown runs it with `eachEvent` as a weather starts (`setWeather`) or ends
//! (`clearWeather`, which only a weather running out calls in Champions,
//! `conditions/countdown.rs`), and as Cloud Nine starts or ends suppressing the weather
//! (`effects/abilities/cloudnine.rs`): it sorts the Pokémon on the field by recorded speed
//! with `speedSort`, a sort of Pokémon rather than of handlers, then runs the event on
//! each in turn, so it's sorted here as Pokémon are, not by the event runner, as the
//! terrain's change is (`terrain_change.rs`). Ties are settled by the roll
//! `…:weather-order`, named after the move being used, if there is one, as
//! `t5:p2a:snowscape:weather-order`, and otherwise after the moment, as the terrain's are
//! (`terrain_change.rs`). The engine traces it for everyone on the field even when nobody
//! reacts, as Showdown sorts them all.
//!
//! Only abilities react in Champions, and each Pokémon has one, so its own handlers never
//! tie.

use crate::battle::Battle;
use crate::effects::{self, Hook};
use crate::speed::{self, Precedence, Ranked};
use crate::trace::Bearer;
use crate::{Effect, Handler, PokemonId, Question, StepError};

impl Battle<'_> {
    /// Showdown's `eachEvent('WeatherChange')`: everyone on the field reacts to the
    /// weather having started, ended, or been suppressed or let act again, fastest first.
    ///
    /// # Errors
    ///
    /// If a roll for their order can't be made, or an effect that reacts returns one.
    pub(crate) fn weather_changed(&mut self) -> Result<(), StepError> {
        let name = self.field_order_name(Question::WeatherOrder);
        let reacting: Vec<Ranked> = self
            .state
            .active()
            .into_iter()
            .filter(|(_, id)| !self.fainted(*id) && !hooks(self, *id).is_empty())
            .map(|(position, id)| {
                let speed = self.state.pokemon(id).recorded_speed();
                Ranked::new(Precedence::speed(speed), position)
            })
            .collect();
        // Showdown sorts everyone on the field, so it meets ties between those that
        // don't react too.
        if !speed::has_tie(&reacting) {
            self.trace_field_ties(name);
        }
        for position in self.speed_sort(reacting, name)? {
            let Some(id) = self.state.at(position) else {
                continue;
            };
            for (effect, hook) in hooks(self, id) {
                if effects::still_has(self, id, effect) {
                    self.trace_handler(effect, Bearer::Pokemon(id), Handler::WeatherChange);
                    (hook.run)(self, id)?;
                }
            }
        }
        Ok(())
    }
}

/// A Pokémon's effects that react to the weather changing, with their hooks.
fn hooks(battle: &Battle<'_>, id: PokemonId) -> Vec<(Effect, Hook)> {
    effects::of(battle, id)
        .into_iter()
        .filter_map(|(effect, hooks)| hooks.weather_change.map(|hook| (effect, hook)))
        .collect()
}
