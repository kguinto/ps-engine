//! The trace of a step: what the engine did, in order. Which effects' handlers ran, what
//! changed, and each roll, each placed in the log. It comes with every step, in
//! [`StepOutput::trace`](crate::StepOutput::trace), for finding out why the engine
//! differs from Showdown, or for showing how a result came about. It's on by default; a
//! caller that doesn't want it turns it off with
//! [`StepOptions::trace`](crate::StepOptions::trace), and then it costs nothing but a
//! check at each place an event would be recorded. It isn't part of the battle's state,
//! and the parity checker doesn't compare it with Showdown.
//!
//! Events are recorded where the engine already funnels its work, not in each effect:
//!
//! - a handler, by the dispatchers that run effects at a moment (`switch_in.rs`,
//!   `effects.rs` after a move, `end_of_turn.rs`, and `use_move.rs` for a move's own);
//! - a change, by the operations in `changes.rs`, which effects change the battle
//!   through;
//! - a roll, from the records in `dice.rs`. Each is added just before the next event or
//!   log line, so it lands in the right place without `dice.rs` knowing about the trace.
//!   An event points to its record in [`StepOutput::rolls`](crate::StepOutput::rolls)
//!   rather than copying it.
//!
//! It's kept small, since it's on by default: an event is a few words, and the only
//! lists are the step's own. Nothing in it depends on a `HashMap`'s order or an address,
//! so the same step always gives the same trace.
//!
//! Effects that only change a calculation, such as Choice Scarf on Speed, run no handler
//! here, so they aren't in the trace yet. The engine's own bookkeeping between turns
//! (`next_turn.rs`), such as ending a Choice item's lock, isn't either.
//!
//! **The names and shapes of events aren't stable yet**, unlike roll names: they will
//! grow as the engine plays more, and may change. The enums are `#[non_exhaustive]`.

use crate::battle::Battle;
use crate::{BoostStat, Effect, EffectName, ItemId, MoveId, PokemonId, PokemonRef, SideId};

/// Something the engine did during a step. Each says where it happened in the step's
/// log, `at`: how many entries of [`StepOutput::log`](crate::StepOutput::log) came
/// before it.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TraceEvent {
    /// An effect's handler ran. What it did comes after it, up to the next handler.
    Handler {
        /// How many entries of the log came before it.
        at: usize,
        /// The effect.
        effect: Effect,
        /// Whose effect it is.
        holder: Holder,
        /// Which of its handlers.
        handler: Handler,
    },
    /// Something in the battle changed.
    Change {
        /// How many entries of the log came before it.
        at: usize,
        /// What changed.
        change: Change,
    },
    /// A roll was made.
    Roll {
        /// How many entries of the log came before it.
        at: usize,
        /// Its place in [`StepOutput::rolls`](crate::StepOutput::rolls), which has its
        /// name and result.
        roll: usize,
        /// Whether its result came from the caller's list of numbers, rather than being
        /// chosen by name or the likeliest.
        drawn: bool,
    },
}

/// Whose an effect is, or what a condition is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holder {
    /// A Pokémon, as it was then.
    Pokemon(PokemonRef),
    /// A side.
    Side(SideId),
    /// The whole field.
    Field,
}

/// Which of an effect's handlers ran, by Showdown's name for it without `on`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Handler {
    /// Its holder came in: `onStart`.
    Start,
    /// Anyone came in: `onAnySwitchIn`.
    AnySwitchIn,
    /// Anyone used a move: `onAnyAfterMove`.
    AnyAfterMove,
    /// The end of the turn: `onResidual`.
    Residual,
    /// The end of the turn, for an effect on the field: `onFieldResidual`.
    FieldResidual,
    /// The end of the turn, for an effect on a side: `onSideResidual`.
    SideResidual,
    /// A move checks whether it can hit: `onTryHit`.
    TryHit,
    /// A move hit: `onHit`.
    Hit,
}

impl Handler {
    /// Showdown's name for it, such as `onStart`.
    #[must_use]
    pub const fn showdown_name(self) -> &'static str {
        match self {
            Self::Start => "onStart",
            Self::AnySwitchIn => "onAnySwitchIn",
            Self::AnyAfterMove => "onAnyAfterMove",
            Self::Residual => "onResidual",
            Self::FieldResidual => "onFieldResidual",
            Self::SideResidual => "onSideResidual",
            Self::TryHit => "onTryHit",
            Self::Hit => "onHit",
        }
    }
}

/// A change to the battle, made through one of the engine's operations.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Change {
    /// A stat stage.
    Boost {
        /// Whose.
        pokemon: PokemonRef,
        /// The stat.
        stat: BoostStat,
        /// The stage before.
        from: i8,
        /// The stage after.
        to: i8,
    },
    /// HP.
    Hp {
        /// Whose.
        pokemon: PokemonRef,
        /// Before.
        from: u16,
        /// After.
        to: u16,
    },
    /// A move's PP.
    Pp {
        /// Whose.
        pokemon: PokemonRef,
        /// The move.
        id: MoveId,
        /// Before.
        from: u8,
        /// After.
        to: u8,
    },
    /// An item was used up.
    ItemUsedUp {
        /// Whose.
        pokemon: PokemonRef,
        /// The item.
        item: ItemId,
    },
    /// A condition started, counted down or ended: weather, terrain, or a condition on
    /// the field, a side or a Pokémon.
    Condition {
        /// What it's on.
        on: Holder,
        /// The condition.
        name: EffectName,
        /// How long it has left now.
        left: Remaining,
    },
}

/// How long a condition has left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remaining {
    /// This many turns.
    Turns(u8),
    /// Until something ends it.
    UntilEnded,
    /// It has ended.
    Ended,
}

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
    pub(crate) fn trace_handler(&mut self, effect: Effect, holder: HolderId, handler: Handler) {
        if !self.recorder.on {
            return;
        }
        let holder = self.holder(holder);
        self.trace(|at| TraceEvent::Handler {
            at,
            effect,
            holder,
            handler,
        });
    }

    /// Records a change. `change` is only called if the trace is on.
    pub(crate) fn trace_change(&mut self, change: impl FnOnce(&Self) -> Change) {
        if self.recorder.on {
            let change = change(self);
            self.trace(|at| TraceEvent::Change { at, change });
        }
    }

    /// What a holder is called in the trace.
    pub(crate) fn holder(&self, holder: HolderId) -> Holder {
        match holder {
            HolderId::Pokemon(id) => Holder::Pokemon(self.pokemon_ref(id)),
            HolderId::Side(side) => Holder::Side(side),
            HolderId::Field => Holder::Field,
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

/// Whose an effect is, or what a condition is on, inside the engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HolderId {
    Pokemon(PokemonId),
    Side(SideId),
    Field,
}
