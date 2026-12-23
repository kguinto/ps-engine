//! The operations that start, change, count down and end conditions on the field, a
//! side, a slot or a Pokémon, and a Pokémon's status: the only code that changes them.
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
//! Baton Pass and Shed Tail pass conditions on to the Pokémon that comes in, as
//! Showdown's `copyVolatileFrom`: each copy keeps its state and the turns it has left,
//! but has no number, as Showdown copies them before the Pokémon counts as on the field.
//!
//! A condition started again while it's there may change its state, as Showdown's
//! `onRestart` does; that's done here too.
//!
//! The end of the turn counts conditions down here (`end_of_turn.rs` gathers them): one
//! that runs out is taken away, then its end handler runs. A Pokémon leaving the field
//! loses its conditions with no handler (`Pokemon::leave_field`), as Showdown's
//! `clearVolatile` does.

use super::{
    ConditionHooks, ConditionKind, ConditionResidual, Conditions, DragOut, EffectState,
    PseudoWeather, SideCondition, SlotCondition, StartOrder, Status, Terrain, Toxic, Volatile,
    Weather,
};
use ps_data::SelfSwitch;

use crate::battle::Battle;
use crate::trace::{ConditionChange, Holding};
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
    pub(crate) const fn holding(self) -> Holding {
        match self {
            Self::Weather | Self::Terrain | Self::PseudoWeather(_) => Holding::Field,
            Self::Side(side, _) => Holding::Side(side),
            Self::Slot(position, _) => Holding::Slot(position),
            Self::Volatile(pokemon, _) => Holding::Pokemon(pokemon),
        }
    }
}

/// What every condition has, wherever it is.
#[derive(Clone, Copy)]
struct Found {
    effect: Effect,
    hooks: &'static ConditionHooks,
    duration: Option<u8>,
    order: StartOrder,
}

fn found<C: ConditionKind>(
    state: &EffectState<C>,
    hooks: fn(&C) -> &'static ConditionHooks,
) -> Found {
    Found {
        effect: state.condition.effect(),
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
        self.state.side_mut(side).conditions.push(state);
        self.trace_condition(At::Side(side, id), ConditionChange::Started);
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
        self.state.side_mut(position.side).slots[position.slot.index()].push(state);
        self.trace_condition(At::Slot(position, id), ConditionChange::Started);
    }

    /// Starts a condition on a Pokémon, which it doesn't have yet. It's numbered if the
    /// Pokémon is on the field.
    pub(crate) fn start_volatile(
        &mut self,
        pokemon: PokemonId,
        condition: Volatile,
        duration: Option<u8>,
    ) {
        let (id, hooks) = (condition.id(), condition.hooks());
        let on_field = self.state.position(pokemon).is_some();
        let state = self.new_state(condition, duration, hooks, on_field);
        self.state.pokemon_mut(pokemon).volatiles_mut().push(state);
        self.trace_condition(At::Volatile(pokemon, id), ConditionChange::Started);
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
        let volatiles = self.state.pokemon_mut(pokemon).volatiles_mut();
        let state = volatiles.find_mut(id).expect("it's there");
        state.condition = condition;
        state.duration = duration;
        self.trace_condition(At::Volatile(pokemon, id), ConditionChange::Restarted);
    }

    /// Passes on what a Pokémon leaving the field by Baton Pass or Shed Tail gives the one
    /// coming in, as Showdown's `copyVolatileFrom`: Baton Pass's stat stages and every
    /// condition on it that can be passed on, or Shed Tail's substitute alone. The copies
    /// go in the order the originals started, and aren't numbered. Showdown then runs
    /// each copy's `Copy` handler, which only Gastro Acid, Power Trick and Power Shift
    /// have, none of them ported.
    pub(crate) fn copy_volatiles(&mut self, from: PokemonId, to: PokemonId, passed: SelfSwitch) {
        let shed_tail = passed == SelfSwitch::ShedTail;
        if !shed_tail {
            let boosts = *self.state.pokemon(from).boosts();
            for (stat, stage) in boosts.changed() {
                self.set_boost(to, stat, stage);
            }
        }
        let copies: Vec<EffectState<Volatile>> = self
            .state
            .pokemon(from)
            .volatiles()
            .iter()
            .filter(|state| {
                if shed_tail {
                    state.condition.id() == "substitute"
                } else {
                    !state.condition.hooks().no_copy
                }
            })
            .map(|state| EffectState {
                order: StartOrder::NONE,
                ..state.clone()
            })
            .collect();
        for copy in copies {
            let id = copy.condition.id();
            self.state.pokemon_mut(to).volatiles_mut().push(copy);
            self.trace_condition(At::Volatile(to, id), ConditionChange::Copied);
        }
    }

    /// Changes the state of a condition on a Pokémon, if it's there, as Confusion counts
    /// the moves it has left.
    pub(crate) fn update_volatile(
        &mut self,
        pokemon: PokemonId,
        id: &'static str,
        change: impl FnOnce(&mut Volatile),
    ) {
        let Some(state) = self.state.pokemon_mut(pokemon).volatiles_mut().find_mut(id) else {
            return;
        };
        let before = state.condition.clone();
        change(&mut state.condition);
        if state.condition != before {
            self.trace_condition(At::Volatile(pokemon, id), ConditionChange::Changed);
        }
    }

    /// Gives a Pokémon a status, in place of any it has, numbered if it's on the field.
    /// The caller has checked that it can have it, and runs its start handler.
    pub(crate) fn start_status(&mut self, pokemon: PokemonId, status: Status) {
        self.number_status(pokemon);
        *self.state.pokemon_mut(pokemon).status_mut() = Some(status);
        self.trace_change(|battle| Change::Status {
            pokemon: battle.pokemon_ref(pokemon),
            status: status.status_id(),
        });
    }

    /// Changes the state of a Pokémon's status, if it has one, as sleep counts down.
    pub(crate) fn update_status(&mut self, pokemon: PokemonId, change: impl FnOnce(&mut Status)) {
        let holder = self.state.pokemon_mut(pokemon);
        let order = holder.status_order();
        let Some(status) = holder.status_mut().as_mut() else {
            return;
        };
        let before = *status;
        change(status);
        let after = *status;
        if after == before {
            return;
        }
        self.trace_change(|battle| Change::Condition {
            on: battle.holder(Holding::Pokemon(pokemon)),
            effect: after.effect(),
            what: ConditionChange::Changed,
            left: None,
            order,
        });
    }

    /// Toxic poison counts from the start again as its holder comes in: Showdown's
    /// `onSwitchIn` for it, which says nothing, so its place among what acts then can't
    /// matter.
    pub(crate) fn restart_toxic(&mut self, pokemon: PokemonId) {
        self.update_status(pokemon, |status| {
            if let Status::Toxic(toxic) = status {
                *toxic = Toxic { stage: 0 };
            }
        });
    }

    /// Takes away a Pokémon's status, with no line: the caller writes any.
    pub(crate) fn clear_status(&mut self, pokemon: PokemonId) {
        let Some(status) = self.state.pokemon_mut(pokemon).status_mut().take() else {
            return;
        };
        self.trace_change(|battle| Change::StatusCured {
            pokemon: battle.pokemon_ref(pokemon),
            status: status.status_id(),
        });
    }

    /// Takes a condition away without its end handler, if it's there, as when using Trick
    /// Room again ends it, or a Pokémon recharges. The caller writes any line.
    pub(crate) fn remove_condition(&mut self, at: At) {
        let Some(was) = self.find_condition(at) else {
            return;
        };
        match at {
            At::Weather => self.state.field.weather = None,
            At::Terrain => self.state.field.terrain = None,
            At::PseudoWeather(condition) => {
                self.state.field.pseudo_weather.remove(condition.id());
            }
            At::Side(side, id) => {
                self.state.side_mut(side).conditions.remove(id);
            }
            At::Slot(position, id) => {
                self.state.side_mut(position.side).slots[position.slot.index()].remove(id);
            }
            At::Volatile(pokemon, id) => {
                self.state.pokemon_mut(pokemon).volatiles_mut().remove(id);
            }
        }
        self.trace_change(|battle| Change::Condition {
            on: battle.holder(at.holding()),
            effect: was.effect,
            what: ConditionChange::Ended,
            left: None,
            order: was.order,
        });
    }

    /// Counts a condition down by a turn, at the end of the turn. One that runs out is
    /// taken away, then its end handler runs. Says whether it's still there.
    pub(crate) fn count_down(&mut self, at: At) -> bool {
        let Some(was) = self.find_condition(at) else {
            return false;
        };
        let Some(turns) = was.duration else {
            return true;
        };
        let left = turns.saturating_sub(1);
        if left > 0 {
            *self.duration_mut(at).expect("it's there") = Some(left);
            self.trace_condition(at, ConditionChange::CountedDown);
            return true;
        }
        self.remove_condition(at);
        if let Some(end) = was.hooks.end {
            end(self, at.holding(), was.effect);
        }
        false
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
                info.conditions
                    .iter()
                    .map(|state| At::Side(side, state.condition.id())),
            );
            for &slot in self.state.slots() {
                let position = Position::new(side, slot);
                all.extend(
                    info.slots[slot.index()]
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

    /// A Pokémon's conditions that can stop it being forced out, with their handlers, in
    /// the order they started: Showdown's `onDragOut`.
    pub(crate) fn drag_out_volatiles(&self, pokemon: PokemonId) -> Vec<(Effect, DragOut)> {
        self.state
            .pokemon(pokemon)
            .volatiles()
            .iter()
            .filter_map(|state| {
                let drag_out = state.condition.hooks().drag_out?;
                Some((state.condition.effect(), drag_out))
            })
            .collect()
    }

    /// The effect of a condition, as the log names it, if it's there.
    pub(crate) fn condition_effect(&self, at: At) -> Option<Effect> {
        self.find_condition(at).map(|found| found.effect)
    }

    fn find_condition(&self, at: At) -> Option<Found> {
        let field = &self.state.field;
        match at {
            At::Weather => field.weather.as_ref().map(|s| found(s, |c| c.hooks())),
            At::Terrain => field.terrain.as_ref().map(|s| found(s, |c| c.hooks())),
            At::PseudoWeather(condition) => {
                find(&field.pseudo_weather, condition.id(), |c| c.hooks())
            }
            At::Side(side, id) => find(&self.state.side(side).conditions, id, SideCondition::hooks),
            At::Slot(position, id) => find(
                &self.state.side(position.side).slots[position.slot.index()],
                id,
                SlotCondition::hooks,
            ),
            At::Volatile(pokemon, id) => {
                find(self.state.pokemon(pokemon).volatiles(), id, Volatile::hooks)
            }
        }
    }

    fn duration_mut(&mut self, at: At) -> Option<&mut Option<u8>> {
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
                .side_mut(side)
                .conditions
                .find_mut(id)
                .map(|s| &mut s.duration),
            At::Slot(position, id) => state.side_mut(position.side).slots[position.slot.index()]
                .find_mut(id)
                .map(|s| &mut s.duration),
            At::Volatile(pokemon, id) => state
                .pokemon_mut(pokemon)
                .volatiles_mut()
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
            order: self.state.take_start_order(numbered),
        }
    }

    /// Records a change to a condition that's there afterwards.
    fn trace_condition(&mut self, at: At, what: ConditionChange) {
        let Some(now) = self.find_condition(at) else {
            return;
        };
        self.trace_change(|battle| Change::Condition {
            on: battle.holder(at.holding()),
            effect: now.effect,
            what,
            left: now.duration,
            order: now.order,
        });
    }
}
