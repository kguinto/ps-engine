//! Where a step's trace is kept while it runs ([`Recorder`]), and the methods the engine
//! records events with. Each records nothing, and costs only a check, when the trace is
//! off; those that build an event pass a closure, which is only called when it's on.
//!
//! A roll is added to the trace just before the next event or log line
//! ([`Battle::trace_rolls`]), so it lands in the right place without `dice.rs` knowing
//! about the trace.

use crate::battle::Battle;
use crate::trace::{Change, DamageCalculation, Handler, Holder, OrderEntry, TraceEvent};
use crate::{Effect, PokemonId, Position, RollId, SideId};

/// Where a step's trace is kept while it runs.
#[derive(Default)]
pub(crate) struct Recorder {
    /// Whether the trace is wanted.
    on: bool,
    events: Vec<TraceEvent>,
    /// How many of the dice's records are in the trace already.
    rolls: usize,
}

impl Recorder {
    pub(crate) fn new(on: bool) -> Self {
        Self {
            on,
            ..Self::default()
        }
    }

    /// The trace.
    pub(crate) fn finish(self) -> Vec<TraceEvent> {
        self.events
    }
}

impl Battle<'_> {
    /// Records that an effect's handler is about to run.
    pub(crate) fn trace_handler(&mut self, effect: Effect, holder: Bearer, handler: Handler) {
        if !self.recorder.on {
            return;
        }
        let holder = self.holder(holder);
        let moment = self.moment;
        self.trace(|at| TraceEvent::Handler {
            at,
            effect,
            holder,
            handler,
            moment,
        });
    }

    /// Records an order. `entries` is only called if the trace is on.
    pub(crate) fn trace_order(
        &mut self,
        name: RollId,
        entries: impl FnOnce(&Self) -> Vec<OrderEntry>,
    ) {
        if self.recorder.on {
            let entries = entries(self);
            self.trace(|at| TraceEvent::Order { at, name, entries });
        }
    }

    /// Records a tie, if there is one: `tied` has a group in it.
    pub(crate) fn trace_tie(&mut self, name: RollId, tied: &[Vec<Position>], rolled: bool) {
        if self.recorder.on && !tied.is_empty() {
            let tied = tied.to_vec();
            self.trace(|at| TraceEvent::Tie {
                at,
                name,
                tied,
                rolled,
            });
        }
    }

    /// Records the ties among everyone on the field by recorded speed, which Showdown
    /// meets where it sorts them all to run an event on each (`eachEvent`) and the engine
    /// has nothing to roll for, since no tie among those that react can change anything.
    pub(crate) fn trace_field_ties(&mut self, name: RollId) {
        if !self.recorder.on {
            return;
        }
        let mut active: Vec<(i32, Position)> = self
            .state
            .active()
            .into_iter()
            .filter(|(_, id)| !self.fainted(*id))
            .map(|(position, id)| (self.state.pokemon(id).recorded_speed(), position))
            .collect();
        active.sort_by_key(|(speed, position)| (-speed, *position));
        let tied = tied_groups(&active);
        self.trace_tie(name, &tied, false);
    }

    /// Records a damage calculation. `calculation` is only called if the trace is on.
    pub(crate) fn trace_damage(&mut self, calculation: impl FnOnce(&Self) -> DamageCalculation) {
        if self.recorder.on {
            let calculation = calculation(self);
            self.trace(|at| TraceEvent::Damage { at, calculation });
        }
    }

    /// Whether the trace is on, for work that's only needed for it.
    pub(crate) const fn tracing(&self) -> bool {
        self.recorder.on
    }

    /// Records a change. `change` is only called if the trace is on.
    pub(crate) fn trace_change(&mut self, change: impl FnOnce(&Self) -> Change) {
        if self.recorder.on {
            let change = change(self);
            self.trace(|at| TraceEvent::Change { at, change });
        }
    }

    /// What a holder is called in the trace.
    pub(crate) fn holder(&self, holder: Bearer) -> Holder {
        match holder {
            Bearer::Pokemon(id) => Holder::Pokemon(self.pokemon_ref(id)),
            Bearer::Side(side) => Holder::Side(side),
            Bearer::Slot(position) => Holder::Slot(position),
            Bearer::Field => Holder::Field,
        }
    }

    fn trace(&mut self, event: impl FnOnce(usize) -> TraceEvent) {
        self.trace_rolls();
        let at = self.log_len();
        self.recorder.events.push(event(at));
    }

    /// Adds the rolls made since the last event to the trace. It's called before each
    /// event and log line, and at the end of the step, so nothing comes between a roll
    /// and its place in the trace.
    pub(crate) fn trace_rolls(&mut self) {
        let made = self.dice.records().len();
        if !self.recorder.on || made == self.recorder.rolls {
            return;
        }
        let at = self.log_len();
        let drawn = self.dice.draws_numbers();
        for roll in self.recorder.rolls..made {
            let chosen = self.dice.records()[roll].chosen;
            self.recorder.events.push(TraceEvent::Roll {
                at,
                roll,
                drawn: drawn && !chosen,
            });
        }
        self.recorder.rolls = made;
    }
}

/// The groups of positions with the same key, in a list sorted by it, each of at least
/// two.
pub(crate) fn tied_groups<K: PartialEq>(sorted: &[(K, Position)]) -> Vec<Vec<Position>> {
    sorted
        .chunk_by(|a, b| a.0 == b.0)
        .filter(|group| group.len() > 1)
        .map(|group| group.iter().map(|(_, position)| *position).collect())
        .collect()
}

/// Whose an effect is, or what a condition is on, inside the engine: a [`Holder`] with a
/// Pokémon's id in place of its reference.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Bearer {
    Pokemon(PokemonId),
    Side(SideId),
    Slot(Position),
    Field,
}

impl Bearer {
    /// The Pokémon, if it's one.
    pub(crate) const fn pokemon(self) -> Option<PokemonId> {
        match self {
            Self::Pokemon(id) => Some(id),
            Self::Side(_) | Self::Slot(_) | Self::Field => None,
        }
    }
}
