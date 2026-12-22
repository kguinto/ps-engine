//! The trace of a step: what the engine did, in order. Which effects' handlers ran, what
//! changed, each roll, and how each hit's damage was worked out, each placed in the log.
//! It comes with every step, in [`StepOutput::trace`](crate::StepOutput::trace), for
//! finding out why the engine differs from Showdown, or for showing how a result came
//! about. It's on by default; a
//! caller that doesn't want it turns it off with
//! [`StepOptions::trace`](crate::StepOptions::trace), and then it costs nothing but a
//! check at each place an event would be recorded. It isn't part of the battle's state,
//! and the parity checker doesn't compare it with Showdown.
//!
//! Events are recorded where the engine already funnels its work, not in each effect:
//!
//! - a handler, by the dispatchers that run effects at a moment (`switch_in.rs`,
//!   `effects.rs` after a move and at each check for waiting effects, `end_of_turn.rs`,
//!   `use_move.rs` for a move's own, and `changes.rs` for an ability that's just been
//!   gained);
//! - a change, by the operations in `changes.rs`, which effects change the battle
//!   through, a Pokémon fainting, in `faint.rs`, and one dragged out, in `drag.rs`;
//! - a damage calculation's steps, by `damage.rs`, which keeps them only when the trace
//!   is on;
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
//! (`next_turn.rs`) isn't either, except for a condition it ends, such as a Choice item's
//! lock, which goes through the operations.
//!
//! **The trace is unstable until the engine's first release.** Its events' names and
//! shapes may change between versions before then, and will grow as the engine plays
//! more: show it, but don't store it or parse it for logic. The enums are
//! `#[non_exhaustive]`.

use crate::battle::Battle;
use crate::conditions::StartOrder;
use crate::{
    AbilityId, BoostStat, Effect, ItemId, MoveId, PokemonId, PokemonRef, Position, SideId, StatusId,
};

/// Something the engine did during a step. Each says where it happened in the step's
/// log, `at`: how many entries of [`StepOutput::log`](crate::StepOutput::log) came
/// before it.
///
/// **Unstable until the engine's first release.** The names and shapes of events, and of
/// the types in them, may change between versions before then, and will grow as the
/// engine plays more: show them, but don't store them or parse them for logic.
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
    /// Something in the battle changed. A change to the same value isn't recorded.
    Change {
        /// How many entries of the log came before it.
        at: usize,
        /// What changed.
        change: Change,
    },
    /// The damage of one hit was worked out, step by step. It comes once the calculation
    /// is done, after any lines it wrote, such as a critical hit's.
    Damage {
        /// How many entries of the log came before it.
        at: usize,
        /// The calculation.
        calculation: DamageCalculation,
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

/// How the damage of one hit was worked out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DamageCalculation {
    /// Who used the move.
    pub user: PokemonRef,
    /// The move.
    pub id: MoveId,
    /// Who it hit.
    pub target: PokemonRef,
    /// Whether it was a critical hit.
    pub crit: bool,
    /// The damage.
    pub damage: u32,
    /// Each step, in order. A move that does fixed damage has none.
    pub steps: Vec<CalculationStep>,
}

/// One step of a calculation.
///
/// Steps are named as the parity harness names Showdown's, so the two can be set side by
/// side: `crit-stage`, `base-power`, `attack-stat` and `defence-stat` (the stat at its
/// stage), `attack` and `defence` (after effects), `base-damage`, `add-2`, `spread`,
/// `weather`, `crit`, `random`, `stab`, `type`, `burn`, `final` and `minimum`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalculationStep {
    /// What the step is.
    pub name: &'static str,
    /// The value going in, for a step that changes one.
    pub from: Option<u32>,
    /// The value coming out.
    pub to: u32,
    /// The multiplier, in 4096ths, for a step that multiplies.
    pub modifier: Option<u32>,
    /// A stat stage, or for `type`, how many times the damage was doubled (negative:
    /// halved).
    pub stage: Option<i8>,
    /// Effects that changed this step.
    pub effects: Vec<Effect>,
}

/// Whose an effect is, or what a condition is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holder {
    /// A Pokémon, as it was then.
    Pokemon(PokemonRef),
    /// A side.
    Side(SideId),
    /// A position on the field, whoever is in it.
    Slot(Position),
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
    /// An attack hurt the effect's holder: `onDamagingHit`.
    DamagingHit,
    /// A check for effects waiting to act, after each action: `onUpdate`.
    Update,
    /// The effect's holder is about to have its stats changed: `onTryBoost`.
    TryBoost,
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
            Self::DamagingHit => "onDamagingHit",
            Self::Update => "onUpdate",
            Self::TryBoost => "onTryBoost",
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
    /// A Pokémon was given a status.
    Status {
        /// Whose.
        pokemon: PokemonRef,
        /// The status.
        status: StatusId,
    },
    /// A Pokémon fainted, and left the field.
    Fainted {
        /// Who, as it was before it left.
        pokemon: PokemonRef,
    },
    /// A move such as Roar dragged a Pokémon out, and another in, in its place.
    Dragged {
        /// The one dragged out, as it was before it left.
        out: PokemonRef,
        /// The one dragged in.
        came_in: PokemonRef,
    },
    /// A Pokémon was given another ability, as Trace gives it.
    Ability {
        /// Whose.
        pokemon: PokemonRef,
        /// The ability before.
        from: AbilityId,
        /// The ability after.
        to: AbilityId,
    },
    /// An item was used up.
    ItemUsedUp {
        /// Whose.
        pokemon: PokemonRef,
        /// The item.
        item: ItemId,
    },
    /// A condition started, counted down or ended: on the field, a side, a slot or a
    /// Pokémon.
    Condition {
        /// What it's on.
        on: Holder,
        /// The condition, as the log names it.
        effect: Effect,
        /// What happened to it.
        what: ConditionChange,
        /// The turns it has left now, if it's still there and lasts a number of turns.
        left: Option<u8>,
        /// When its state was made: Showdown's `effectOrder`.
        order: StartOrder,
    },
}

/// What happened to a condition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ConditionChange {
    /// It started.
    Started,
    /// It counted down a turn, and is still there.
    CountedDown,
    /// It ended, or was taken away.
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
    pub(crate) fn trace_handler(&mut self, effect: Effect, holder: Holding, handler: Handler) {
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
    pub(crate) fn holder(&self, holder: Holding) -> Holder {
        match holder {
            Holding::Pokemon(id) => Holder::Pokemon(self.pokemon_ref(id)),
            Holding::Side(side) => Holder::Side(side),
            Holding::Slot(position) => Holder::Slot(position),
            Holding::Field => Holder::Field,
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
pub(crate) enum Holding {
    Pokemon(PokemonId),
    Side(SideId),
    Slot(Position),
    Field,
}
