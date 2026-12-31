//! Conditions at the end of the turn: which ones act or count down then, for
//! `end_of_turn.rs` to sort with everything else that acts, and counting one down.
//!
//! A condition that runs out is taken away and its end handler runs, as ending it any
//! other way does (`lifecycle.rs`). Then, for a Pokémon's condition, comes what it does
//! as it runs out that can fail ([`Volatile::ran_out`]): end handlers can't, but
//! Showdown's `onEnd` for a rampage (`lockedmove.rs`) rolls for the confusion it starts.
//! A weather that runs out is followed by everyone's reaction to the change
//! (`weather_change.rs`), which can fail too.

#[cfg(doc)]
use super::Volatile;
use super::lifecycle::At;
use super::{ConditionKind, ConditionResidual};
use crate::battle::Battle;
use crate::trace::ConditionChange;
use crate::{PokemonId, Position, SideId, StepError};

impl Battle<'_> {
    /// Counts a condition down by a turn, at the end of the turn. One that runs out is
    /// taken away, then its end handler runs, and then what a Pokémon's condition does
    /// as it runs out that can fail ([`Volatile::ran_out`]). Says whether it's still
    /// there.
    ///
    /// # Errors
    ///
    /// If what the condition does as it runs out returns one.
    pub(crate) fn count_down(&mut self, at: At) -> Result<bool, StepError> {
        let Some(was) = self.find_condition(at) else {
            return Ok(false);
        };
        let Some(turns) = was.duration else {
            return Ok(true);
        };
        let left = turns.saturating_sub(1);
        if left > 0 {
            *self.duration_mut(at).expect("it's there") = Some(left);
            self.trace_condition(at, ConditionChange::CountedDown);
            return Ok(true);
        }
        let volatile = match at {
            At::Volatile(pokemon, id) => self
                .state
                .pokemon(pokemon)
                .volatiles()
                .find(id)
                .map(|state| (pokemon, state.condition.clone())),
            _ => None,
        };
        self.end_condition(at);
        if let Some((pokemon, condition)) = volatile {
            condition.ran_out(self, pokemon)?;
        }
        // Showdown's `clearWeather` runs `WeatherChange` once the weather's end has
        // said so.
        if at == At::Weather {
            self.weather_changed()?;
        }
        Ok(false)
    }

    /// The conditions on the field, the sides and the slots that act or count down at the
    /// end of the turn, with when. A Pokémon's are gathered with its other effects.
    pub(crate) fn residual_conditions(&self) -> Vec<(At, ConditionResidual)> {
        let field = &self.state.field;
        let mut all: Vec<At> = Vec::new();
        all.extend(field.weather.as_ref().map(|_| At::Weather));
        all.extend(
            field
                .pseudo_weather
                .iter()
                .map(|state| At::PseudoWeather(state.condition)),
        );
        all.extend(field.terrain.as_ref().map(|_| At::Terrain));
        for side in SideId::ALL {
            let info = self.state.side(side);
            all.extend(
                info.conditions()
                    .iter()
                    .map(|state| At::Side(side, state.condition.id())),
            );
            for &slot in self.state.slots() {
                let position = Position::new(side, slot);
                all.extend(
                    info.slot_conditions(slot)
                        .iter()
                        .map(|state| At::Slot(position, state.condition.id())),
                );
            }
        }
        all.into_iter()
            .filter_map(|at| {
                let found = self.find_condition(at)?;
                let residual = found.hooks.residual?;
                (residual.run.is_some() || found.duration.is_some()).then_some((at, residual))
            })
            .collect()
    }

    /// A Pokémon's conditions that act at the end of the turn, with when, in the order
    /// they started.
    pub(crate) fn residual_volatiles(&self, pokemon: PokemonId) -> Vec<(At, ConditionResidual)> {
        self.state
            .pokemon(pokemon)
            .volatiles()
            .iter()
            .filter_map(|state| {
                let residual = state.condition.hooks().residual?;
                Some((At::Volatile(pokemon, state.condition.id()), residual))
            })
            .collect()
    }
}
