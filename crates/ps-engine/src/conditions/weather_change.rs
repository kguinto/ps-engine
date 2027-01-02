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
//! (`terrain_change.rs`), with each later change in the same use counted in the stage's
//! place, `t5:p1b:skillswap:change2:weather-order`; a Pokémon coming in, even one Roar
//! drags in, names it after the switch-in, `t5:switch-in:weather-order`. Once anyone reacts, everyone on the
//! field that hasn't fainted is sorted, as Showdown sorts them all: the roll then lists
//! every order of each tied group, with Showdown's odds, and takes as many numbers from
//! a list as Showdown's shuffle does, though where a Pokémon that doesn't react goes
//! changes nothing, so the roll says it matters only if two that react are tied
//! together. When nobody reacts, no order can change anything, so the ties are only
//! traced.
//!
//! Only abilities react in Champions, and each Pokémon has one, so its own handlers never
//! tie.

use crate::battle::Battle;
use crate::effects::{self, Hook};
use crate::speed::{Precedence, Ranked};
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
        // Everyone on the field that hasn't fainted, by recorded speed, as Showdown
        // sorts them whether or not they react.
        let mut reacting = Vec::new();
        let mut field = Vec::new();
        for (position, id) in self.state.active() {
            if self.fainted(id) {
                continue;
            }
            if !hooks(self, id).is_empty() {
                reacting.push(position);
            }
            let speed = self.state.pokemon(id).recorded_speed();
            field.push(Ranked::new(Precedence::speed(speed), position));
        }
        if reacting.is_empty() {
            self.trace_field_ties(name);
            return Ok(());
        }
        // `reacting` is fixed here, before the sort, while each Pokémon's hooks are read
        // again on its turn below. One that gained a hook partway through wouldn't count
        // toward whether the order's roll matters. Nothing in Champions gains one before its
        // turn: only Forecast reacts to the weather, and changing a forme gives no one a
        // hook.
        for position in self.speed_sort_field(field, &reacting, name)? {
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

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::conditions::Weather;
    use crate::state::BattleState;
    use crate::trace::{Holder, TraceEvent};
    use crate::{
        AbilityId, Odds, Position, RollRecord, RollValue, Rolls, SideId, Slot, sample_battle,
    };

    /// The sample battle, with p1a, p1b, p2a and p2b given the recorded speeds `speeds`,
    /// in that order, and each of `forecasters` given Forecast, and the ids of the
    /// Pokémon in those places.
    fn field_at(speeds: [i32; 4], forecasters: &[usize]) -> (BattleState, [PokemonId; 4]) {
        let (mut state, ids) = sample_battle::at_speeds("leftovers", speeds);
        let forecast = AbilityId::new("forecast").unwrap();
        for &holder in forecasters {
            state.pokemon_for_test(ids[holder]).set_ability(forecast);
        }
        (state, ids)
    }

    /// The position of `side` and `slot`.
    fn at(side: SideId, slot: Slot) -> Position {
        Position::new(side, slot)
    }

    /// A tie traced: the groups tied, and whether it was rolled.
    type Tie = (Vec<Vec<Position>>, bool);

    /// Starts the rain on `state` and runs the event, with the order of everyone on the
    /// field set to `chosen`, if given. Gives back the Pokémon whose handlers ran, in
    /// order, the rolls taken and the ties traced, each with whether it was rolled.
    fn rain_starts(
        state: &BattleState,
        chosen: Option<RollValue>,
    ) -> (Vec<PokemonId>, Vec<RollRecord>, Vec<Tie>) {
        let name =
            Battle::new(state, Rolls::likeliest(), false).field_order_name(Question::WeatherOrder);
        let chosen: BTreeMap<_, _> = chosen.map(|value| (name, value)).into_iter().collect();
        let rolls = Rolls {
            chosen: &chosen,
            ..Rolls::likeliest()
        };
        let mut battle = Battle::new(state, rolls, true);
        battle.start_weather(Weather::RainDance, 5);
        battle.weather_changed().unwrap();
        assert!(battle.dice.records().iter().all(|record| record.chosen));
        let rolled = battle.dice.records().to_vec();
        let mut ran = Vec::new();
        let mut ties = Vec::new();
        for event in std::mem::take(&mut battle.recorder).finish() {
            match event {
                TraceEvent::Handler {
                    holder: Holder::Pokemon(pokemon),
                    handler: Handler::WeatherChange,
                    ..
                } => ran.push(pokemon.id),
                TraceEvent::Tie {
                    name: tied_at,
                    tied,
                    rolled,
                    ..
                } if tied_at == name => ties.push((tied, rolled)),
                _ => {}
            }
        }
        (ran, rolled, ties)
    }

    #[test]
    fn everyone_on_the_field_is_sorted_though_only_some_react() {
        // All four tie on Speed, and only p1a and p2b have Forecast: Showdown shuffles
        // all four, so the roll lists every order of the four, and the order set by name
        // puts p2b first.
        let (state, [p1a, _, _, p2b]) = field_at([100; 4], &[0, 3]);
        let order = vec![
            at(SideId::P2, Slot::B),
            at(SideId::P1, Slot::B),
            at(SideId::P2, Slot::A),
            at(SideId::P1, Slot::A),
        ];
        let (ran, rolled, _) = rain_starts(&state, Some(RollValue::Order(order.clone())));
        assert_eq!(ran, vec![p2b, p1a]);
        let [record] = rolled.as_slice() else {
            panic!("one roll, not {rolled:?}");
        };
        assert_eq!(record.value, RollValue::Order(order));
        assert!(record.matters);
        assert_eq!(
            record.default,
            RollValue::Order(vec![
                at(SideId::P1, Slot::A),
                at(SideId::P1, Slot::B),
                at(SideId::P2, Slot::A),
                at(SideId::P2, Slot::B),
            ])
        );
        assert_eq!(record.options.len(), 24);
        let odds = Odds {
            numerator: 1,
            denominator: 24,
        };
        assert!(record.options.iter().all(|option| option.odds == odds));
        // One number for each place but the last, as Showdown's shuffle of four takes.
        assert_eq!(record.numbers.len(), 3);
    }

    #[test]
    fn one_that_reacts_is_shuffled_with_those_it_ties_with() {
        // p1a, p1b and p2a tie on Speed and only p1a has Forecast: no two that react
        // tie, but Showdown still shuffles the three, so the roll is made, with every
        // order of the three, and a value naming them all is taken.
        let (state, [p1a, ..]) = field_at([100, 100, 100, 50], &[0]);
        let order = vec![
            at(SideId::P2, Slot::A),
            at(SideId::P1, Slot::A),
            at(SideId::P1, Slot::B),
        ];
        let (ran, rolled, ties) = rain_starts(&state, Some(RollValue::Order(order.clone())));
        assert_eq!(ran, vec![p1a]);
        let [record] = rolled.as_slice() else {
            panic!("one roll, not {rolled:?}");
        };
        assert_eq!(record.value, RollValue::Order(order));
        assert!(!record.matters);
        assert_eq!(record.options.len(), 6);
        assert_eq!(record.numbers.len(), 2);
        let group = vec![
            at(SideId::P1, Slot::A),
            at(SideId::P1, Slot::B),
            at(SideId::P2, Slot::A),
        ];
        assert_eq!(ties, vec![(vec![group], true)]);
    }

    #[test]
    fn a_tie_only_among_those_that_dont_react_is_rolled_too() {
        // p1a has Forecast and is fastest; the other three tie on Speed: Showdown still
        // shuffles them, so the roll is made, with every order of the three, and a value
        // naming them is taken.
        let (state, [p1a, ..]) = field_at([200, 100, 100, 100], &[0]);
        let order = vec![
            at(SideId::P2, Slot::B),
            at(SideId::P1, Slot::B),
            at(SideId::P2, Slot::A),
        ];
        let (ran, rolled, _) = rain_starts(&state, Some(RollValue::Order(order.clone())));
        assert_eq!(ran, vec![p1a]);
        let [record] = rolled.as_slice() else {
            panic!("one roll, not {rolled:?}");
        };
        assert_eq!(record.value, RollValue::Order(order));
        assert!(!record.matters);
        assert_eq!(record.options.len(), 6);
        assert_eq!(record.numbers.len(), 2);
    }

    #[test]
    fn a_tie_with_nobody_reacting_is_traced_but_not_rolled() {
        // All four tie on Speed and nobody has Forecast: no order can change anything,
        // so the tie is only traced.
        let (state, _) = field_at([100; 4], &[]);
        let (ran, rolled, ties) = rain_starts(&state, None);
        assert!(ran.is_empty());
        assert!(rolled.is_empty());
        let everyone = vec![
            at(SideId::P1, Slot::A),
            at(SideId::P1, Slot::B),
            at(SideId::P2, Slot::A),
            at(SideId::P2, Slot::B),
        ];
        assert_eq!(ties, vec![(vec![everyone], false)]);
    }
}
