//! The operations that start, count down and end conditions on the field, a side or a
//! slot: the only code that changes them.
//!
//! Each one numbers what it starts as Showdown does (`initEffectState`): a condition on
//! a side or a slot takes the battle's next [`StartOrder`], and a condition on the whole
//! field takes none. The number is taken when the condition is added, whether or not
//! anything comes of it. Each records the change in the step's trace (`trace.rs`), and
//! leaves the log to its caller or to the condition's own handlers.
//!
//! A condition that may not last a number of turns can't be started with one: the
//! condition's hooks say which may (`ConditionHooks::lasts`), and starting one with a
//! number of turns otherwise is a bug, stopped here.
//!
//! The end of the turn counts conditions down here (`end_of_turn.rs` gathers them): one
//! that runs out is taken away, then its end handler runs.

use super::{
    ConditionHooks, ConditionKind, ConditionResidual, Conditions, EffectState, PseudoWeather,
    SideCondition, SlotCondition, StartOrder, Terrain, Weather,
};
use crate::battle::Battle;
use crate::trace::Holding;
use crate::{Change, Effect, Position, Remaining, SideId};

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
}

impl At {
    /// What it's on.
    pub(crate) const fn holding(self) -> Holding {
        match self {
            Self::Weather | Self::Terrain | Self::PseudoWeather(_) => Holding::Field,
            Self::Side(side, _) => Holding::Side(side),
            Self::Slot(position, _) => Holding::Slot(position),
        }
    }
}

impl Battle<'_> {
    /// Starts a weather for a number of turns, replacing the one there.
    pub(crate) fn start_weather(&mut self, weather: Weather, turns: u8) {
        let state = self.new_state(weather, Some(turns), weather.hooks(), false);
        self.state.field.weather = Some(state);
        self.trace_start(At::Weather, weather.effect(), Some(turns));
    }

    /// Starts a terrain for a number of turns, replacing the one there.
    pub(crate) fn start_terrain(&mut self, terrain: Terrain, turns: u8) {
        let state = self.new_state(terrain, Some(turns), terrain.hooks(), false);
        self.state.field.terrain = Some(state);
        self.trace_start(At::Terrain, terrain.effect(), Some(turns));
    }

    /// Starts a pseudo-weather, which isn't there yet.
    pub(crate) fn start_pseudo_weather(&mut self, condition: PseudoWeather, duration: Option<u8>) {
        let state = self.new_state(condition, duration, condition.hooks(), false);
        self.state.field.pseudo_weather.push(state);
        let at = At::PseudoWeather(condition);
        self.trace_start(at, condition.effect(), duration);
    }

    /// Starts a condition on a side, which isn't there yet.
    pub(crate) fn start_side_condition(
        &mut self,
        side: SideId,
        condition: SideCondition,
        duration: Option<u8>,
    ) {
        let (id, effect) = (condition.id(), condition.effect());
        let hooks = condition.hooks();
        let state = self.new_state(condition, duration, hooks, true);
        self.state.side_mut(side).conditions.push(state);
        self.trace_start(At::Side(side, id), effect, duration);
    }

    /// Starts a condition on a slot, which isn't there yet.
    pub(crate) fn start_slot_condition(
        &mut self,
        position: Position,
        condition: SlotCondition,
        duration: Option<u8>,
    ) {
        let (id, effect) = (condition.id(), condition.effect());
        let hooks = condition.hooks();
        let state = self.new_state(condition, duration, hooks, true);
        self.state.side_mut(position.side).slots[position.slot.index()].push(state);
        self.trace_start(At::Slot(position, id), effect, duration);
    }

    /// Takes a condition away without its end handler, if it's there, as when using Trick
    /// Room again ends it. The caller writes any line.
    pub(crate) fn remove_condition(&mut self, at: At) {
        let Some(effect) = self.condition_effect(at) else {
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
        }
        self.trace_change(|battle| Change::Condition {
            on: battle.holder(at.holding()),
            name: effect.name(),
            left: Remaining::Ended,
        });
    }

    /// Counts a condition down by a turn, at the end of the turn. One that runs out is
    /// taken away, then its end handler runs. Says whether it's still there.
    ///
    pub(crate) fn count_down(&mut self, at: At) -> bool {
        let Some(effect) = self.condition_effect(at) else {
            return false;
        };
        let Some(state) = self.duration_mut(at) else {
            return true;
        };
        let Some(turns) = state.as_mut() else {
            return true;
        };
        *turns = turns.saturating_sub(1);
        let left = *turns;
        if left > 0 {
            self.trace_change(|battle| Change::Condition {
                on: battle.holder(at.holding()),
                name: effect.name(),
                left: Remaining::Turns(left),
            });
            return true;
        }
        let hooks = self.condition_hooks(at).expect("it's there");
        self.remove_condition(at);
        if let Some(end) = hooks.end {
            end(self, at.holding(), effect);
        }
        false
    }

    /// The conditions on the field, the sides and the slots that act or count down at the
    /// end of the turn, with when.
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
                let hooks = self.condition_hooks(at)?;
                let lasting = self.condition_duration(at).is_some();
                let residual = hooks.residual?;
                (residual.run.is_some() || lasting).then_some((at, residual))
            })
            .collect()
    }

    /// The effect of a condition, as the log names it, if it's there.
    pub(crate) fn condition_effect(&self, at: At) -> Option<Effect> {
        let field = &self.state.field;
        match at {
            At::Weather => field.weather.as_ref().map(|s| s.condition.effect()),
            At::Terrain => field.terrain.as_ref().map(|s| s.condition.effect()),
            At::PseudoWeather(condition) => field
                .pseudo_weather
                .contains(condition.id())
                .then(|| condition.effect()),
            At::Side(side, id) => effect_in(&self.state.side(side).conditions, id),
            At::Slot(position, id) => effect_in(
                &self.state.side(position.side).slots[position.slot.index()],
                id,
            ),
        }
    }

    /// A condition's hooks, if it's there.
    pub(crate) fn condition_hooks(&self, at: At) -> Option<&'static ConditionHooks> {
        let field = &self.state.field;
        match at {
            At::Weather => field.weather.as_ref().map(|s| s.condition.hooks()),
            At::Terrain => field.terrain.as_ref().map(|s| s.condition.hooks()),
            At::PseudoWeather(condition) => field
                .pseudo_weather
                .contains(condition.id())
                .then(|| condition.hooks()),
            At::Side(side, id) => self
                .state
                .side(side)
                .conditions
                .find(id)
                .map(|s| s.condition.hooks()),
            At::Slot(position, id) => self.state.side(position.side).slots[position.slot.index()]
                .find(id)
                .map(|s| s.condition.hooks()),
        }
    }

    /// How many turns a condition has left, if it's there and lasts a number of turns.
    fn condition_duration(&self, at: At) -> Option<u8> {
        let field = &self.state.field;
        match at {
            At::Weather => field.weather.as_ref().and_then(|s| s.duration),
            At::Terrain => field.terrain.as_ref().and_then(|s| s.duration),
            At::PseudoWeather(condition) => field
                .pseudo_weather
                .find(condition.id())
                .and_then(|s| s.duration),
            At::Side(side, id) => self
                .state
                .side(side)
                .conditions
                .find(id)
                .and_then(|s| s.duration),
            At::Slot(position, id) => self.state.side(position.side).slots[position.slot.index()]
                .find(id)
                .and_then(|s| s.duration),
        }
    }

    fn duration_mut(&mut self, at: At) -> Option<&mut Option<u8>> {
        match at {
            At::Weather => self.state.field.weather.as_mut().map(|s| &mut s.duration),
            At::Terrain => self.state.field.terrain.as_mut().map(|s| &mut s.duration),
            At::PseudoWeather(condition) => self
                .state
                .field
                .pseudo_weather
                .find_mut(condition.id())
                .map(|s| &mut s.duration),
            At::Side(side, id) => self
                .state
                .side_mut(side)
                .conditions
                .find_mut(id)
                .map(|s| &mut s.duration),
            At::Slot(position, id) => self.state.side_mut(position.side).slots
                [position.slot.index()]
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
        let order = if numbered {
            self.state.take_start_order(true)
        } else {
            StartOrder::NONE
        };
        EffectState {
            condition,
            duration,
            order,
        }
    }

    fn trace_start(&mut self, at: At, effect: Effect, duration: Option<u8>) {
        let left = duration.map_or(Remaining::UntilEnded, Remaining::Turns);
        self.trace_change(|battle| Change::Condition {
            on: battle.holder(at.holding()),
            name: effect.name(),
            left,
        });
    }
}

fn effect_in<C: ConditionKind>(conditions: &Conditions<C>, id: &str) -> Option<Effect> {
    conditions.find(id).map(|state| state.condition.effect())
}
