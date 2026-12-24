//! The trace of a step: what the engine did, in order. Which effects' handlers ran, and
//! at which moment, what changed, each roll, each order actions and handlers were put
//! in, with each tie met, and how each hit's damage was worked out, each placed in the
//! log.
//! It comes with every step, in [`StepOutput::trace`](crate::StepOutput::trace), for
//! finding out why the engine differs from Showdown, or for showing how a result came
//! about. A step that stops with an error gives it back as far as it got, in
//! [`StoppedStep::trace`](crate::StoppedStep::trace), with the log and rolls it points
//! into. It's on by default; a caller that doesn't want it turns it off with
//! [`StepOptions::trace`](crate::StepOptions::trace), and then it costs little: a check
//! at each place an event would be recorded, and the small lists of effects that a
//! damage calculation builds either way. It isn't part of the battle's state, and the
//! parity checker doesn't compare it with Showdown.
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
//! - an order, and a tie in it, by `speed_sort` in `speed.rs`, which nearly every sort by
//!   Speed goes through, and by `switch_in.rs`, which sorts on its own;
//! - a tie the engine doesn't roll for, since the order couldn't change anything, where
//!   Showdown sorts and would shuffle: everyone on the field for an event nothing ported
//!   reacts to (`effects.rs`, `changes.rs`, `field_countdown.rs`), Pokémon coming in
//!   whose effects don't clash (`switch_in.rs`), and conditions that only run out at the
//!   end of the turn (`end_of_turn.rs`). Each Showdown tie then has a counterpart, though
//!   Showdown can meet a tie the engine doesn't know of, between effects it hasn't
//!   ported;
//! - something unsupported met where an error can't be returned, by
//!   `Battle::stop_later` in `battle.rs`;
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
//! here, so they aren't in the trace yet. Nor is the order of a Pokémon's own effects on
//! a calculation, which has no tie to settle, or the engine's own bookkeeping between
//! turns (`next_turn.rs`), except for a condition it ends, such as a Choice item's lock,
//! which goes through the operations.
//!
//! Some changes don't go through the operations either, so they aren't recorded as
//! changes: the switches in `send_out.rs`, Mega Evolution's change of forme, the move a
//! Pokémon used last (`set_last_move`), the flags for being trapped, and the Speed
//! recorded when a Pokémon comes in or is sorted. The handlers that run around them are
//! in the trace, though.
//!
//! **The trace is unstable until the engine's first release.** Its events' names and
//! shapes may change between versions before then, and will grow as the engine plays
//! more: show it, but don't store it or parse it for logic. The enums are
//! `#[non_exhaustive]`.

use crate::battle::Battle;
use crate::conditions::StartOrder;
use crate::{
    AbilityId, BoostStat, Effect, ItemId, Moment, MoveId, PokemonId, PokemonRef, Position, RollId,
    SideId, StatusId, StepError,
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
        /// The moment the battle was at, which names the ties settled in it, such as
        /// `after-p1a` in `t3:after-p1a:effect-order`. It leaves out which time the moment
        /// has come up, which a tie's name counts for each question, as in
        /// `t3:after-p1a#2:effect-order`. During a move, it's the moment of the move's
        /// action; the move's own rolls are named after the move.
        moment: Moment,
    },
    /// Actions or handlers were put in order, as Showdown's `speedSort`. It comes after
    /// any tie in it, and the roll that settled the tie.
    Order {
        /// How many entries of the log came before it.
        at: usize,
        /// The name of the roll that settles a tie in it, whether or not there was one.
        name: RollId,
        /// What was put in order, first to last.
        entries: Vec<OrderEntry>,
    },
    /// Some things were tied, where Showdown settles ties at random. A tie that's
    /// rolled comes just before its roll.
    Tie {
        /// How many entries of the log came before it.
        at: usize,
        /// The roll's name, or the name it would have had.
        name: RollId,
        /// Each group of tied positions. Someone with two effects can be in a group
        /// twice.
        tied: Vec<Vec<Position>>,
        /// Whether the engine rolled for it. It doesn't where the order couldn't change
        /// anything, as when Showdown sorts everyone on the field for an event nothing
        /// ported reacts to. Showdown shuffles those too, so they're here to set beside
        /// its ties.
        rolled: bool,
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
    /// Something unsupported was met inside a calculation that can't return an error, as
    /// when a Focus Sash is used up in the damage step. The step carries on to the next
    /// check for waiting effects, or its end, then stops with the first such error,
    /// whatever else went wrong in between. This marks where it was met.
    Unsupported {
        /// How many entries of the log came before it.
        at: usize,
        /// The error the step stops with.
        error: StepError,
    },
}

/// One thing in an order, with what put it there. A sort leaves out the parts it
/// doesn't use: switches go by Speed alone, and an effect at the end of the turn has a
/// sub-order but no priority.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OrderEntry {
    /// Whose it is. A side's effect goes by its first position.
    pub position: Position,
    /// The move, or the effect whose handler it is. `None` for a switch or a Mega
    /// Evolution.
    pub what: Option<Effect>,
    /// Its priority.
    pub priority: Option<i8>,
    /// The fraction added to its priority, in tenths, such as Quick Claw's 1.
    pub fraction: Option<i8>,
    /// The Speed it went by: the Speed when the queue was sorted for an action (negative
    /// under Trick Room), or the recorded speed of a handler's holder.
    pub speed: Option<i32>,
    /// Showdown's sub-order, such as 7 for an ability and 8 for an item.
    pub sub_order: Option<u8>,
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
/// side: `crit-stage`, `base-power`, `attack-stat` and `defense-stat` (the stat at its
/// stage), `attack` and `defense` (after effects), `base-damage`, `add-2`, `spread`,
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
#[non_exhaustive]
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
    /// Its holder came in, or a condition started: `onStart`.
    Start,
    /// A condition was started again while it was there: `onRestart`.
    Restart,
    /// A condition ended: `onEnd`.
    End,
    /// Anyone came in: `onAnySwitchIn`.
    AnySwitchIn,
    /// The effect's holder came in, for an entry hazard on its side: `onSwitchIn`.
    SwitchIn,
    /// Anyone used a move: `onAnyAfterMove`.
    AnyAfterMove,
    /// Anyone is about to use a move, after its `move` line: `onAnyTryMove`.
    AnyTryMove,
    /// The effect's holder used a move: `onAfterMove`.
    AfterMove,
    /// The end of the turn: `onResidual`.
    Residual,
    /// The end of the turn, for an effect on the field: `onFieldResidual`.
    FieldResidual,
    /// The end of the turn, for an effect on a side: `onSideResidual`.
    SideResidual,
    /// A move checks whether it can hit: `onTryHit`.
    TryHit,
    /// A move is about to be used, after its `move` line: the move's own `onTryMove`.
    TryMove,
    /// A move checks whether the effect's holder is out of its reach: `onInvulnerability`.
    Invulnerability,
    /// A move hit: `onHit`.
    Hit,
    /// An attack hurt the effect's holder: `onDamagingHit`.
    DamagingHit,
    /// A move reached none of its targets: `onMoveFail`.
    MoveFail,
    /// A check for effects waiting to act, after each action: `onUpdate`.
    Update,
    /// The effect's holder is about to have its stats changed: `onTryBoost`.
    TryBoost,
    /// The effect's holder is about to lose HP: `onDamage`.
    Damage,
    /// The effect's holder is about to hit a target: `onSourceTryPrimaryHit`.
    SourceTryPrimaryHit,
    /// The effect's holder has used an attack: `onAfterMoveSecondarySelf`.
    AfterMoveSecondarySelf,
    /// A move is about to force the effect's holder out: `onDragOut`.
    DragOut,
    /// The weather makes the effect's holder react to it: `onWeather`.
    Weather,
    /// The stats of the effect's holder or an ally are about to change:
    /// `onAllyTryBoost`.
    AllyTryBoost,
    /// A status is about to start on the effect's holder: `onSetStatus`.
    SetStatus,
    /// A status is about to start on the effect's holder or its ally: `onAllySetStatus`.
    AllySetStatus,
    /// A condition is about to start on the effect's holder: `onTryAddVolatile`.
    TryAddVolatile,
    /// A condition is about to start on the effect's holder or its ally:
    /// `onAllyTryAddVolatile`.
    AllyTryAddVolatile,
    /// The effect's holder is about to use a move: `onBeforeMove`.
    BeforeMove,
    /// A move checks whether it can be used at all: `onTry`.
    Try,
    /// The effect's holder or its ally has just lost its item: `onAllyAfterUseItem`.
    AllyAfterUseItem,
    /// A move hit the substitute of the effect's holder: `onAfterSubDamage`.
    AfterSubDamage,
    /// The effect's holder may have lost half its HP: `onEmergencyExit`.
    EmergencyExit,
    /// The effect's holder attacks, and the power is worked out: `onBasePower`.
    BasePower,
    /// Anyone attacks, and the power is worked out: `onAnyBasePower`.
    AnyBasePower,
    /// The effect's holder attacks with its Attack: `onModifyAtk`.
    ModifyAtk,
    /// The effect's holder attacks with its Special Attack: `onModifySpA`.
    ModifySpA,
    /// The effect's holder is hit by an attack using Attack: `onSourceModifyAtk`.
    SourceModifyAtk,
    /// The effect's holder is hit by an attack using Special Attack:
    /// `onSourceModifySpA`.
    SourceModifySpA,
    /// The effect's holder is hit by an attack against its Defense: `onModifyDef`.
    ModifyDef,
    /// The effect's holder is hit by an attack against its Special Defense:
    /// `onModifySpD`.
    ModifySpD,
    /// The final change to the damage of the holder's attack: `onModifyDamage`.
    ModifyDamage,
    /// The final change to the damage of an attack on the holder:
    /// `onSourceModifyDamage`.
    SourceModifyDamage,
    /// The final change to the damage of anyone's attack: `onAnyModifyDamage`.
    AnyModifyDamage,
}

impl Handler {
    /// Showdown's name for it, such as `onStart`.
    #[must_use]
    pub const fn showdown_name(self) -> &'static str {
        match self {
            Self::Start => "onStart",
            Self::Restart => "onRestart",
            Self::End => "onEnd",
            Self::AnySwitchIn => "onAnySwitchIn",
            Self::SwitchIn => "onSwitchIn",
            Self::AnyAfterMove => "onAnyAfterMove",
            Self::AnyTryMove => "onAnyTryMove",
            Self::TryMove => "onTryMove",
            Self::Invulnerability => "onInvulnerability",
            Self::AfterMove => "onAfterMove",
            Self::Residual => "onResidual",
            Self::FieldResidual => "onFieldResidual",
            Self::SideResidual => "onSideResidual",
            Self::TryHit => "onTryHit",
            Self::Hit => "onHit",
            Self::DamagingHit => "onDamagingHit",
            Self::MoveFail => "onMoveFail",
            Self::Update => "onUpdate",
            Self::TryBoost => "onTryBoost",
            Self::Damage => "onDamage",
            Self::SourceTryPrimaryHit => "onSourceTryPrimaryHit",
            Self::AfterMoveSecondarySelf => "onAfterMoveSecondarySelf",
            Self::DragOut => "onDragOut",
            Self::Weather => "onWeather",
            Self::AllyTryBoost => "onAllyTryBoost",
            Self::SetStatus => "onSetStatus",
            Self::AllySetStatus => "onAllySetStatus",
            Self::TryAddVolatile => "onTryAddVolatile",
            Self::AllyTryAddVolatile => "onAllyTryAddVolatile",
            Self::BeforeMove => "onBeforeMove",
            Self::Try => "onTry",
            Self::AllyAfterUseItem => "onAllyAfterUseItem",
            Self::AfterSubDamage => "onAfterSubDamage",
            Self::EmergencyExit => "onEmergencyExit",
            Self::BasePower => "onBasePower",
            Self::AnyBasePower => "onAnyBasePower",
            Self::ModifyAtk => "onModifyAtk",
            Self::ModifySpA => "onModifySpA",
            Self::SourceModifyAtk => "onSourceModifyAtk",
            Self::SourceModifySpA => "onSourceModifySpA",
            Self::ModifyDef => "onModifyDef",
            Self::ModifySpD => "onModifySpD",
            Self::ModifyDamage => "onModifyDamage",
            Self::SourceModifyDamage => "onSourceModifyDamage",
            Self::AnyModifyDamage => "onAnyModifyDamage",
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
    /// A Pokémon's status was cured or taken away.
    StatusCured {
        /// Whose.
        pokemon: PokemonRef,
        /// The status it had.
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
    /// An item was used up, or popped, as an Air Balloon does.
    ItemUsedUp {
        /// Whose.
        pokemon: PokemonRef,
        /// The item.
        item: ItemId,
    },
    /// A Pokémon gave its item to another, as Symbiosis does.
    ItemGiven {
        /// Who gave it.
        from: PokemonRef,
        /// Who got it.
        to: PokemonRef,
        /// The item.
        item: ItemId,
    },
    /// A condition started, changed, counted down or ended: on the field, a side, a slot
    /// or a Pokémon, or a Pokémon's status changed its state.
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
    /// Its own state changed, as when sleep, confusion or Metronome counts.
    Changed,
    /// It started again while it was there, which changed its state, as Showdown's
    /// `onRestart`.
    Restarted,
    /// It was passed on by Baton Pass or Shed Tail to the Pokémon coming in, which now
    /// has a copy.
    Copied,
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

    /// Records where something unsupported was met, for [`Battle::stop_later`].
    pub(crate) fn trace_unsupported(&mut self, error: &StepError) {
        if self.recorder.on {
            let error = error.clone();
            self.trace(|at| TraceEvent::Unsupported { at, error });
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
    /// has nothing to roll for, since nothing ported reacts.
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
