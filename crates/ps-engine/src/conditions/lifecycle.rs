//! The operations that start, change, count down and end conditions on the field, a
//! side, a slot or a Pokémon: with `state/writes/status.rs` for a Pokémon's status, the
//! only code that changes them.
//!
//! Each one numbers what it starts as Showdown does (`initEffectState`): a condition on
//! a side or a slot, and one on a Pokémon while it's on the field, takes the battle's
//! next [`StartOrder`]; a condition on the whole field takes none. The number is taken
//! when the condition is added, whether or not anything comes of it. Each records the
//! change in the step's trace (`trace.rs`), and leaves the log to its caller or to the
//! condition's own handlers.
//!
//! A condition that may not last a number of turns can't be started with one: the
//! condition's hooks say which may (`ConditionHooks::lasts`), and starting one with a
//! number of turns otherwise is a bug, stopped here.
//!
//! Passing conditions on with Baton Pass and Shed Tail is in `copy_volatiles.rs`.
//!
//! A condition started again while it's there may change its state, as Showdown's
//! `onRestart` does; that's done here too.
//!
//! Ending a condition takes it away, then runs its end handler, except that a
//! pseudo-weather's end handler runs first, as Showdown's `removePseudoWeather` does.
//! Neither ending nor taking away a condition, as Showdown's `removeVolatile` does it,
//! touches a Pokémon with no HP left. Counting conditions down at the end of the turn is
//! in `countdown.rs`. A Pokémon leaving the field loses its conditions with no handler
//! ([`Battle::leave_field`]), as Showdown's `clearVolatile` does, and frees any Pokémon it
//! trapped with a move such as Mean Look (`trapped.rs`).

use super::{
    ConditionHooks, ConditionKind, ConditionValue, Conditions, EffectState, PseudoWeather,
    SideCondition, SlotCondition, StartOrder, Terrain, Volatile, Weather, Writer,
};

use crate::battle::Battle;
use crate::trace::{Bearer, ConditionChange};
use crate::{Change, Effect, PokemonId, Position, SideId};

/// Where a condition is, and which it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum At {
    /// The weather.
    Weather,
    /// The terrain.
    Terrain,
    /// A pseudo-weather.
    PseudoWeather(PseudoWeather),
    /// A side's condition, by Showdown's id.
    Side(SideId, &'static str),
    /// A slot's condition, by Showdown's id.
    Slot(Position, &'static str),
    /// A Pokémon's condition, by Showdown's id.
    Volatile(PokemonId, &'static str),
}

impl At {
    /// What it's on.
    pub(crate) const fn bearer(self) -> Bearer {
        match self {
            Self::Weather | Self::Terrain | Self::PseudoWeather(_) => Bearer::Field,
            Self::Side(side, _) => Bearer::Side(side),
            Self::Slot(position, _) => Bearer::Slot(position),
            Self::Volatile(pokemon, _) => Bearer::Pokemon(pokemon),
        }
    }
}

/// What every condition has, wherever it is.
#[derive(Clone, Copy)]
pub(super) struct Found {
    pub effect: Effect,
    pub shown_as: Effect,
    pub hooks: &'static ConditionHooks,
    pub duration: Option<u8>,
    pub order: StartOrder,
}

fn found<C: ConditionKind>(
    state: &EffectState<C>,
    hooks: fn(&C) -> &'static ConditionHooks,
) -> Found {
    Found {
        effect: state.condition.effect(),
        shown_as: state.condition.shown_as(),
        hooks: hooks(&state.condition),
        duration: state.duration,
        order: state.order,
    }
}

fn find<C: ConditionKind>(
    conditions: &Conditions<C>,
    id: &str,
    hooks: fn(&C) -> &'static ConditionHooks,
) -> Option<Found> {
    conditions.find(id).map(|state| found(state, hooks))
}

impl Battle<'_> {
    /// Starts a weather for a number of turns, replacing the one there.
    pub(crate) fn start_weather(&mut self, weather: Weather, turns: u8) {
        let state = self.new_state(weather, Some(turns), weather.hooks(), false);
        self.state.field.weather = Some(state);
        self.trace_condition(At::Weather, ConditionChange::Started);
    }

    /// Starts a terrain for a number of turns, replacing the one there.
    pub(crate) fn start_terrain(&mut self, terrain: Terrain, turns: u8) {
        let state = self.new_state(terrain, Some(turns), terrain.hooks(), false);
        self.state.field.terrain = Some(state);
        self.trace_condition(At::Terrain, ConditionChange::Started);
    }

    /// Starts a pseudo-weather, which isn't there yet.
    pub(crate) fn start_pseudo_weather(&mut self, condition: PseudoWeather, duration: Option<u8>) {
        let state = self.new_state(condition, duration, condition.hooks(), false);
        self.state.field.pseudo_weather.push(state);
        self.trace_condition(At::PseudoWeather(condition), ConditionChange::Started);
    }

    /// Starts a condition on a side, which isn't there yet.
    pub(crate) fn start_side_condition(
        &mut self,
        side: SideId,
        condition: SideCondition,
        duration: Option<u8>,
    ) {
        let (id, hooks) = (condition.id(), condition.hooks());
        let state = self.new_state(condition, duration, hooks, true);
        self.state
            .side_conditions_mut(side, Writer::new())
            .push(state);
        self.trace_condition(At::Side(side, id), ConditionChange::Started);
    }

    /// Changes the state of a condition on a side that's there, as Toxic Spikes' layers,
    /// keeping when it started and the turns it has left. It's recorded only if the state
    /// differs.
    pub(crate) fn change_side_condition(&mut self, side: SideId, condition: SideCondition) {
        let id = condition.id();
        let state = self
            .state
            .side_conditions_mut(side, Writer::new())
            .find_mut(id)
            .expect("it's there");
        if state.condition != condition {
            state.condition = condition;
            self.trace_condition(At::Side(side, id), ConditionChange::Changed);
        }
    }

    /// Starts a condition on a slot, which isn't there yet.
    pub(crate) fn start_slot_condition(
        &mut self,
        position: Position,
        condition: SlotCondition,
        duration: Option<u8>,
    ) {
        let (id, hooks) = (condition.id(), condition.hooks());
        let state = self.new_state(condition, duration, hooks, true);
        self.state
            .slot_conditions_mut(position, Writer::new())
            .push(state);
        self.trace_condition(At::Slot(position, id), ConditionChange::Started);
    }

    /// Changes the state of a condition on a slot that's there, as Healing Wish's after a
    /// swap, keeping when it started and the turns it has left. It's recorded only if the
    /// state differs.
    pub(crate) fn change_slot_condition(&mut self, position: Position, condition: SlotCondition) {
        let id = condition.id();
        let state = self
            .state
            .slot_conditions_mut(position, Writer::new())
            .find_mut(id)
            .expect("it's there");
        if state.condition != condition {
            state.condition = condition;
            self.trace_condition(At::Slot(position, id), ConditionChange::Changed);
        }
    }

    /// Starts a condition on a Pokémon, which it doesn't have yet. It's numbered if the
    /// Pokémon is active on the field, as Showdown's `initEffectState` numbers it, so not
    /// if it was revived in its slot and waits there to switch back in
    /// (`Battle::inactive_in_slot`).
    pub(crate) fn start_volatile(
        &mut self,
        pokemon: PokemonId,
        condition: Volatile,
        duration: Option<u8>,
    ) {
        let (id, hooks) = (condition.id(), condition.hooks());
        let on_field =
            self.state.position(pokemon).is_some() && !self.inactive_in_slot.contains(&pokemon);
        let state = self.new_state(condition, duration, hooks, on_field);
        self.state.volatiles_mut(pokemon, Writer::new()).push(state);
        self.trace_condition(At::Volatile(pokemon, id), ConditionChange::Started);
    }

    /// Changes the state of a condition on a Pokémon, as Metronome's count, if it has it.
    /// It's recorded only if the state differs.
    pub(crate) fn change_volatile(&mut self, pokemon: PokemonId, condition: Volatile) {
        let id = condition.id();
        let Some(state) = self
            .state
            .volatiles_mut(pokemon, Writer::new())
            .find_mut(id)
        else {
            return;
        };
        if state.condition != condition {
            state.condition = condition;
            self.trace_condition(At::Volatile(pokemon, id), ConditionChange::Changed);
        }
    }

    /// Changes the state and the turns left of a condition on a Pokémon that's there,
    /// keeping when it started, as a condition's `onRestart` does in Showdown when it's
    /// started again, such as the Protect counter's.
    pub(crate) fn restart_volatile(
        &mut self,
        pokemon: PokemonId,
        condition: Volatile,
        duration: Option<u8>,
    ) {
        let id = condition.id();
        assert!(
            duration.is_none() || condition.hooks().lasts,
            "{id} doesn't last a number of turns"
        );
        let volatiles = self.state.volatiles_mut(pokemon, Writer::new());
        let state = volatiles.find_mut(id).expect("it's there");
        state.condition = condition;
        state.duration = duration;
        self.trace_condition(At::Volatile(pokemon, id), ConditionChange::Restarted);
    }

    /// Takes a Pokémon off the field, as Showdown's `clearVolatile`: first the conditions
    /// linked to it end, on it and on the others they link it to (`trapped.rs`), then it
    /// loses the rest of what lasts only while it's on the field (`Pokemon::leave_field`),
    /// except an Illusion disguise on a patch that kept it (`illusion.rs`).
    pub(crate) fn leave_field(&mut self, pokemon: PokemonId) {
        let disguise = self.disguise_kept_off_field(pokemon);
        super::trapped::unlink(self, pokemon);
        self.write_left_field(pokemon, Writer::new());
        self.keep_disguise_off_field(pokemon, disguise);
    }

    /// Changes the state of a condition on a Pokémon, if it's there, as Confusion counts
    /// the moves it has left.
    pub(crate) fn update_volatile(
        &mut self,
        pokemon: PokemonId,
        id: &'static str,
        change: impl FnOnce(&mut Volatile),
    ) {
        let tracing = self.tracing();
        let Some(state) = self
            .state
            .volatiles_mut(pokemon, Writer::new())
            .find_mut(id)
        else {
            return;
        };
        // Only copied to compare when the trace is on, as the other writes do.
        let before = tracing.then(|| state.condition.clone());
        change(&mut state.condition);
        let changed = before.is_some_and(|before| state.condition != before);
        if changed {
            self.trace_condition(At::Volatile(pokemon, id), ConditionChange::Changed);
        }
    }

    /// Takes a condition off a Pokémon with HP left, without its end handler, if it's
    /// there: Showdown's `removeVolatile` for a condition whose end handler the caller
    /// runs itself. Like `removeVolatile`, it does nothing to a Pokémon with no HP. Says
    /// whether it took it. Where Showdown deletes a condition directly, with no such
    /// check, the engine uses [`Battle::remove_condition`].
    pub(crate) fn remove_volatile(&mut self, pokemon: PokemonId, id: &'static str) -> bool {
        let at = At::Volatile(pokemon, id);
        if self.state.pokemon(pokemon).hp() == 0 || self.find_condition(at).is_none() {
            return false;
        }
        self.remove_condition(at);
        true
    }

    /// Takes a condition away without its end handler, if it's there, as when using Trick
    /// Room again ends it, or a Pokémon recharges. The caller writes any line. Unlike
    /// [`Battle::remove_volatile`], it takes one from a Pokémon with no HP too.
    pub(crate) fn remove_condition(&mut self, at: At) {
        let Some(was) = self.find_condition(at) else {
            return;
        };
        let value = self.tracing().then(|| self.condition_value(at)).flatten();
        match at {
            At::Weather => self.state.field.weather = None,
            At::Terrain => self.state.field.terrain = None,
            At::PseudoWeather(condition) => {
                self.state.field.pseudo_weather.remove(condition.id());
            }
            At::Side(side, id) => {
                self.state
                    .side_conditions_mut(side, Writer::new())
                    .remove(id);
            }
            At::Slot(position, id) => {
                self.state
                    .slot_conditions_mut(position, Writer::new())
                    .remove(id);
            }
            At::Volatile(pokemon, id) => {
                self.state.volatiles_mut(pokemon, Writer::new()).remove(id);
            }
        }
        self.trace_change(|battle| Change::Condition {
            on: battle.holder(at.bearer()),
            effect: was.effect,
            what: ConditionChange::Ended,
            left: None,
            order: was.order,
            state: value.expect("the trace is on"),
        });
    }

    /// Ends a condition, if it's there, then runs its end handler, which writes any line:
    /// Showdown's `removeVolatile` and the like, as Mental Herb ends Taunt. A
    /// pseudo-weather's end handler runs first, while it's still there, as Showdown's
    /// `removePseudoWeather` runs `FieldEnd`, so Magic Room's can name who started it.
    /// A condition on a Pokémon with no HP left stays, as `removeVolatile` leaves it: the
    /// Pokémon loses it with no handler as it faints. Says whether it ended.
    pub(crate) fn end_condition(&mut self, at: At) -> bool {
        if let At::Volatile(pokemon, _) = at
            && self.state.pokemon(pokemon).hp() == 0
        {
            return false;
        }
        let Some(was) = self.find_condition(at) else {
            return false;
        };
        if let At::PseudoWeather(_) = at {
            if let Some(end) = was.hooks.end {
                end(self, at.bearer(), was.shown_as);
            }
            self.remove_condition(at);
            return true;
        }
        self.remove_condition(at);
        if let Some(end) = was.hooks.end {
            end(self, at.bearer(), was.shown_as);
        }
        true
    }

    /// The effect of a condition, as the log names it, if it's there.
    pub(crate) fn condition_effect(&self, at: At) -> Option<Effect> {
        self.find_condition(at).map(|found| found.effect)
    }

    pub(super) fn find_condition(&self, at: At) -> Option<Found> {
        let field = &self.state.field;
        match at {
            At::Weather => field.weather.as_ref().map(|s| found(s, |c| c.hooks())),
            At::Terrain => field.terrain.as_ref().map(|s| found(s, |c| c.hooks())),
            At::PseudoWeather(condition) => {
                find(&field.pseudo_weather, condition.id(), |c| c.hooks())
            }
            At::Side(side, id) => {
                find(self.state.side(side).conditions(), id, SideCondition::hooks)
            }
            At::Slot(position, id) => find(
                self.state
                    .side(position.side)
                    .slot_conditions(position.slot),
                id,
                SlotCondition::hooks,
            ),
            At::Volatile(pokemon, id) => {
                find(self.state.pokemon(pokemon).volatiles(), id, Volatile::hooks)
            }
        }
    }

    pub(super) fn duration_mut(&mut self, at: At) -> Option<&mut Option<u8>> {
        let state = &mut self.state;
        match at {
            At::Weather => state.field.weather.as_mut().map(|s| &mut s.duration),
            At::Terrain => state.field.terrain.as_mut().map(|s| &mut s.duration),
            At::PseudoWeather(condition) => state
                .field
                .pseudo_weather
                .find_mut(condition.id())
                .map(|s| &mut s.duration),
            At::Side(side, id) => state
                .side_conditions_mut(side, Writer::new())
                .find_mut(id)
                .map(|s| &mut s.duration),
            At::Slot(position, id) => state
                .slot_conditions_mut(position, Writer::new())
                .find_mut(id)
                .map(|s| &mut s.duration),
            At::Volatile(pokemon, id) => state
                .volatiles_mut(pokemon, Writer::new())
                .find_mut(id)
                .map(|s| &mut s.duration),
        }
    }

    /// A condition's state as it starts, numbered if Showdown numbers it.
    fn new_state<C: ConditionKind>(
        &mut self,
        condition: C,
        duration: Option<u8>,
        hooks: &ConditionHooks,
        numbered: bool,
    ) -> EffectState<C> {
        assert!(
            duration.is_none() || hooks.lasts,
            "{} doesn't last a number of turns",
            condition.id()
        );
        EffectState {
            condition,
            duration,
            order: self.take_start_order(numbered),
        }
    }

    /// Records a change to a condition that's there afterwards.
    pub(super) fn trace_condition(&mut self, at: At, what: ConditionChange) {
        let Some(now) = self.find_condition(at) else {
            return;
        };
        self.trace_change(|battle| Change::Condition {
            on: battle.holder(at.bearer()),
            effect: now.effect,
            what,
            left: now.duration,
            order: now.order,
            state: battle.condition_value(at).expect("it's there"),
        });
    }

    /// A condition's whole state, for the trace, if it's there.
    fn condition_value(&self, at: At) -> Option<ConditionValue> {
        let field = &self.state.field;
        match at {
            At::Weather => field.weather.clone().map(ConditionValue::Weather),
            At::Terrain => field.terrain.clone().map(ConditionValue::Terrain),
            At::PseudoWeather(condition) => field
                .pseudo_weather
                .find(condition.id())
                .cloned()
                .map(ConditionValue::PseudoWeather),
            At::Side(side, id) => self
                .state
                .side(side)
                .conditions()
                .find(id)
                .cloned()
                .map(ConditionValue::Side),
            At::Slot(position, id) => self
                .state
                .side(position.side)
                .slot_conditions(position.slot)
                .find(id)
                .cloned()
                .map(ConditionValue::Slot),
            At::Volatile(pokemon, id) => self
                .state
                .pokemon(pokemon)
                .volatiles()
                .find(id)
                .cloned()
                .map(ConditionValue::Volatile),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conditions::Substitute;
    use crate::{Rolls, TraceEvent, sample_battle};

    #[test]
    fn a_change_to_the_same_state_is_not_recorded() {
        let holder = PokemonId {
            side: SideId::P1,
            index: 0,
        };
        let state = sample_battle::holding("leftovers");
        let mut battle = Battle::new(&state, Rolls::likeliest(), true);
        let substitute = |hp| Volatile::Substitute(Substitute { hp });
        battle.start_volatile(holder, substitute(50), None);
        battle.change_volatile(holder, substitute(50));
        battle.change_volatile(holder, substitute(20));
        let changed = std::mem::take(&mut battle.recorder)
            .finish()
            .into_iter()
            .filter(|event| {
                matches!(
                    event,
                    TraceEvent::Change {
                        change: Change::Condition {
                            what: ConditionChange::Changed,
                            ..
                        },
                        ..
                    }
                )
            })
            .count();
        assert_eq!(changed, 1);
    }
}
