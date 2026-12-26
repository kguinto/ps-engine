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
//!   `use_move.rs` for a move's own, and `ability_change.rs` for an ability that's just
//!   been gained);
//! - a change, by the writes in `state/writes/`, the only code that can change a Pokémon
//!   or a side, and by `conditions/lifecycle.rs` for conditions, so every write to the
//!   state is one (`trace/change.rs` says what each holds, and what's left out); and a
//!   Pokémon fainting, in `faint.rs`, and one dragged out, in `drag.rs`;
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
//! a calculation, which has no tie to settle.
//!
//! The recorder, which keeps the trace while a step runs, is in `trace/recorder.rs`.
//!
//! **The trace is unstable until the engine's first release.** Its events' names and
//! shapes may change between versions before then, and will grow as the engine plays
//! more: show it, but don't store it or parse it for logic. The enums are
//! `#[non_exhaustive]`, except [`Change`], which the parity viewer words without a
//! catch-all.

mod change;
mod recorder;

pub use change::{Change, ConditionChange, OrderOf, Visibility};
pub(crate) use recorder::{Bearer, Recorder, tied_groups};

use crate::{Effect, Moment, MoveId, PokemonRef, Position, RollId, SideId};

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
    /// Something in the battle changed. A write of the same value isn't recorded, but one
    /// that names an event, such as a switch, is.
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
    /// A condition or an ability ended: `onEnd`.
    End,
    /// Anyone came in: `onAnySwitchIn`.
    AnySwitchIn,
    /// The effect's holder came in, for an entry hazard on its side: `onSwitchIn`.
    SwitchIn,
    /// Anyone used a move: `onAnyAfterMove`.
    AnyAfterMove,
    /// Anyone Mega Evolved: `onAnyAfterMega`.
    AnyAfterMega,
    /// Anyone is about to use a move, after its `move` line: `onAnyTryMove`.
    AnyTryMove,
    /// A foe of the effect's holder is about to use a move, after its `move` line:
    /// `onFoeTryMove`.
    FoeTryMove,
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
    /// A move aimed at a side or a team checks whether it can act there, which the
    /// effect's holder or an ally is the first aimed at: `onAllyTryHitSide`.
    AllyTryHitSide,
    /// A move is about to be used, after its `move` line: `onTryMove`, the move's own or
    /// its user's effects'.
    TryMove,
    /// The effect's holder had its move stopped before it was used: `onMoveAborted`.
    MoveAborted,
    /// A move aimed at the effect's holder takes its PP: `onDeductPP`.
    DeductPp,
    /// A move checks whether the effect's holder is out of its reach: `onInvulnerability`.
    Invulnerability,
    /// A move checks whether anyone is out of its reach: `onAnyInvulnerability`.
    AnyInvulnerability,
    /// The effect's holder uses a move, which checks whether its target is out of its
    /// reach: `onSourceInvulnerability`.
    SourceInvulnerability,
    /// A move hit: `onHit`.
    Hit,
    /// An attack hurt the effect's holder: `onDamagingHit`.
    DamagingHit,
    /// An attack by the effect's holder hurt a target: `onSourceDamagingHit`.
    SourceDamagingHit,
    /// An attack has hurt a target, after its `onDamagingHit` handlers: the move's own
    /// `onAfterHit`.
    AfterHit,
    /// A move reached none of its targets: `onMoveFail`.
    MoveFail,
    /// A check for effects waiting to act, after each action: `onUpdate`.
    Update,
    /// The effect's holder is about to have its stats changed: `onTryBoost`.
    TryBoost,
    /// The effect's holder is about to lose HP: `onDamage`.
    Damage,
    /// Anyone is about to lose HP: `onAnyDamage`.
    AnyDamage,
    /// The effect's holder is about to take a critical hit: `onCriticalHit`.
    CriticalHit,
    /// The effect's holder has just flinched: `onFlinch`.
    Flinch,
    /// A move's effectiveness against one of the effect's holder's types is being worked
    /// out: `onEffectiveness`.
    Effectiveness,
    /// The effect's holder's stats have just been changed, or asked to: `onAfterBoost`.
    AfterBoost,
    /// A foe's stats have just been changed, or asked to: `onFoeAfterBoost`.
    FoeAfterBoost,
    /// The effect's holder's stats are about to change, before the cap: `onChangeBoost`.
    ChangeBoost,
    /// One of the effect's holder's stats has just changed: `onAfterEachBoost`.
    AfterEachBoost,
    /// The stat stages a calculation uses are being worked out, for anyone:
    /// `onAnyModifyBoost`.
    AnyModifyBoost,
    /// The effect's holder is about to hit a target: `onSourceTryPrimaryHit`.
    SourceTryPrimaryHit,
    /// A move is about to hit the effect's holder, before its damage is worked out:
    /// `onTryPrimaryHit`.
    TryPrimaryHit,
    /// The effect's holder has used an attack: `onAfterMoveSecondarySelf`.
    AfterMoveSecondarySelf,
    /// An attack that reached the effect's holder is done: `onAfterMoveSecondary`.
    AfterMoveSecondary,
    /// A move is about to force the effect's holder out: `onDragOut`.
    DragOut,
    /// The weather makes the effect's holder react to it: `onWeather`.
    Weather,
    /// The terrain has started, changed or ended: `onTerrainChange`.
    TerrainChange,
    /// The stats of the effect's holder or an ally are about to change:
    /// `onAllyTryBoost`.
    AllyTryBoost,
    /// A status is about to start on the effect's holder: `onSetStatus`.
    SetStatus,
    /// A status is about to start on the effect's holder or its ally: `onAllySetStatus`.
    AllySetStatus,
    /// A status is about to start on anyone on the field: `onAnySetStatus`.
    AnySetStatus,
    /// A status has just started on the effect's holder: `onAfterSetStatus`.
    AfterSetStatus,
    /// A condition is about to start on the effect's holder: `onTryAddVolatile`.
    TryAddVolatile,
    /// A condition is about to start on the effect's holder or its ally:
    /// `onAllyTryAddVolatile`.
    AllyTryAddVolatile,
    /// An attack's side effects on the effect's holder are about to be rolled:
    /// `onModifySecondaries`.
    ModifySecondaries,
    /// The effect's holder's attack's side effects are about to be rolled:
    /// `onSourceModifySecondaries`.
    SourceModifySecondaries,
    /// The effect's holder is about to use a move: `onBeforeMove`.
    BeforeMove,
    /// A foe of the effect's holder is about to use a move: `onFoeBeforeMove`.
    FoeBeforeMove,
    /// The effect's holder, or for a move its user, is about to use a move, just before
    /// its `move` line: `onModifyMove`.
    ModifyMove,
    /// The effect's holder, or for a move its user, is about to use a move, just before
    /// its `onModifyMove`: `onModifyType`.
    ModifyType,
    /// The fraction of priority the effect's holder's move gets this turn is worked out:
    /// `onFractionalPriority`.
    FractionalPriority,
    /// The priority of the effect's holder's move is worked out: `onModifyPriority`.
    ModifyPriority,
    /// A move checks whether it can affect a target, before accuracy: `onTryImmunity`.
    TryImmunity,
    /// A move's own code before anything else in the turn: `beforeTurnCallback`, which
    /// Showdown calls straight from the move.
    BeforeTurnCallback,
    /// A move's own choice of whom it's aimed at: `onModifyTarget`.
    ModifyTarget,
    /// The effect's holder's move is aimed somewhere else: `onRedirectTarget`.
    RedirectTarget,
    /// The effect's holder is checked for being immune to a status or a weather's harm:
    /// `onImmunity`.
    Immunity,
    /// The Speed of the effect's holder, or of a Pokémon on its side, is worked out:
    /// `onModifySpe`.
    ModifySpe,
    /// The weight of the effect's holder is worked out: `onModifyWeight`.
    ModifyWeight,
    /// A move checks whether it can be used at all: `onTry`.
    Try,
    /// The effect's holder has just lost its item: `onAfterUseItem`.
    AfterUseItem,
    /// The effect's holder or its ally has just lost its item: `onAllyAfterUseItem`.
    AllyAfterUseItem,
    /// The effect's holder's ally has just fainted: `onAllyFaint`.
    AllyFaint,
    /// The effect's holder has just fainted: `onFaint`.
    Faint,
    /// The faint queue was resolved, and the effect's holder made the last Pokémon in it
    /// faint: `onSourceAfterFaint`.
    SourceAfterFaint,
    /// A condition was passed on by Baton Pass: `onCopy`.
    Copy,
    /// The effect's holder is about to eat a berry: `onTryEatItem`.
    TryEatItem,
    /// A foe is about to eat a berry: `onFoeTryEatItem`.
    FoeTryEatItem,
    /// The effect's holder has just eaten a berry: `onEatItem`.
    EatItem,
    /// A berry is eaten, for the berry's own effect: `onEat`.
    Eat,
    /// An item is about to be taken from the effect's holder, or given: `onTakeItem`.
    TakeItem,
    /// The effect's holder is about to be healed: `onTryHeal`.
    TryHeal,
    /// Someone is about to be healed by something the effect's holder is the source of:
    /// `onSourceTryHeal`.
    SourceTryHeal,
    /// A move hit the substitute of the effect's holder: `onAfterSubDamage`.
    AfterSubDamage,
    /// The moves of the effect's holder are checked for being disabled as the turn
    /// starts: `onDisableMove`.
    DisableMove,
    /// A foe's moves are checked for being disabled as the turn starts:
    /// `onFoeDisableMove`.
    FoeDisableMove,
    /// Whether the effect's holder can switch out is worked out as the turn starts:
    /// `onTrapPokemon`.
    TrapPokemon,
    /// Whether a foe can switch out is worked out as the turn starts:
    /// `onFoeTrapPokemon`.
    FoeTrapPokemon,
    /// Whether the effect's holder might be trapped is worked out as the turn starts:
    /// `onMaybeTrapPokemon`.
    MaybeTrapPokemon,
    /// Whether a foe might be trapped is worked out as the turn starts:
    /// `onFoeMaybeTrapPokemon`.
    FoeMaybeTrapPokemon,
    /// Showdown asks what the effect's holder is locked into: `onLockMove`. Asking
    /// changes nothing, so it isn't traced (`options/lock.rs`).
    LockMove,
    /// The effect's holder may have lost half its HP: `onEmergencyExit`.
    EmergencyExit,
    /// The effect's holder is about to switch out with HP left: `onSwitchOut`.
    SwitchOut,
    /// The effect's holder attacks, and the power is worked out: `onBasePower`.
    BasePower,
    /// Anyone attacks, and the power is worked out: `onAnyBasePower`.
    AnyBasePower,
    /// The effect's holder or an ally attacks, and the power is worked out:
    /// `onAllyBasePower`.
    AllyBasePower,
    /// The effect's holder is attacked, and the power is worked out: `onSourceBasePower`.
    SourceBasePower,
    /// The effect's holder attacks, and the same-type bonus is worked out:
    /// `onModifySTAB`.
    ModifyStab,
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
    /// A move with an accuracy is aimed at the effect's holder: `onModifyAccuracy`.
    ModifyAccuracy,
    /// The effect's holder uses a move with an accuracy: `onSourceModifyAccuracy`.
    SourceModifyAccuracy,
    /// Anyone's move has its accuracy checked: `onAnyAccuracy`.
    AnyAccuracy,
    /// The effect's holder's move has its accuracy checked: `onSourceAccuracy`.
    SourceAccuracy,
    /// A move is about to hit, once Showdown knows whether it's a spread move:
    /// `onPrepareHit`.
    PrepareHit,
}

impl Handler {
    /// Showdown's name for it, such as `onStart`.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "one arm per handler: a table, which grows with each one ported"
    )]
    pub const fn showdown_name(self) -> &'static str {
        match self {
            Self::Start => "onStart",
            Self::Restart => "onRestart",
            Self::End => "onEnd",
            Self::AnySwitchIn => "onAnySwitchIn",
            Self::SwitchIn => "onSwitchIn",
            Self::AnyAfterMove => "onAnyAfterMove",
            Self::AnyAfterMega => "onAnyAfterMega",
            Self::AnyTryMove => "onAnyTryMove",
            Self::FoeTryMove => "onFoeTryMove",
            Self::TryMove => "onTryMove",
            Self::MoveAborted => "onMoveAborted",
            Self::DeductPp => "onDeductPP",
            Self::Invulnerability => "onInvulnerability",
            Self::AnyInvulnerability => "onAnyInvulnerability",
            Self::SourceInvulnerability => "onSourceInvulnerability",
            Self::AfterMove => "onAfterMove",
            Self::Residual => "onResidual",
            Self::FieldResidual => "onFieldResidual",
            Self::SideResidual => "onSideResidual",
            Self::TryHit => "onTryHit",
            Self::AllyTryHitSide => "onAllyTryHitSide",
            Self::Hit => "onHit",
            Self::DamagingHit => "onDamagingHit",
            Self::SourceDamagingHit => "onSourceDamagingHit",
            Self::AfterHit => "onAfterHit",
            Self::MoveFail => "onMoveFail",
            Self::Update => "onUpdate",
            Self::TryBoost => "onTryBoost",
            Self::Damage => "onDamage",
            Self::AnyDamage => "onAnyDamage",
            Self::CriticalHit => "onCriticalHit",
            Self::Flinch => "onFlinch",
            Self::Effectiveness => "onEffectiveness",
            Self::AfterBoost => "onAfterBoost",
            Self::FoeAfterBoost => "onFoeAfterBoost",
            Self::ChangeBoost => "onChangeBoost",
            Self::AfterEachBoost => "onAfterEachBoost",
            Self::AnyModifyBoost => "onAnyModifyBoost",
            Self::SourceTryPrimaryHit => "onSourceTryPrimaryHit",
            Self::TryPrimaryHit => "onTryPrimaryHit",
            Self::AfterMoveSecondarySelf => "onAfterMoveSecondarySelf",
            Self::AfterMoveSecondary => "onAfterMoveSecondary",
            Self::DragOut => "onDragOut",
            Self::Weather => "onWeather",
            Self::TerrainChange => "onTerrainChange",
            Self::AllyTryBoost => "onAllyTryBoost",
            Self::SetStatus => "onSetStatus",
            Self::AllySetStatus => "onAllySetStatus",
            Self::AnySetStatus => "onAnySetStatus",
            Self::AfterSetStatus => "onAfterSetStatus",
            Self::TryAddVolatile => "onTryAddVolatile",
            Self::AllyTryAddVolatile => "onAllyTryAddVolatile",
            Self::ModifySecondaries => "onModifySecondaries",
            Self::SourceModifySecondaries => "onSourceModifySecondaries",
            Self::BeforeMove => "onBeforeMove",
            Self::FoeBeforeMove => "onFoeBeforeMove",
            Self::ModifyMove => "onModifyMove",
            Self::ModifyType => "onModifyType",
            Self::FractionalPriority => "onFractionalPriority",
            Self::ModifyPriority => "onModifyPriority",
            Self::TryImmunity => "onTryImmunity",
            Self::BeforeTurnCallback => "beforeTurnCallback",
            Self::ModifyTarget => "onModifyTarget",
            Self::RedirectTarget => "onRedirectTarget",
            Self::Immunity => "onImmunity",
            Self::ModifySpe => "onModifySpe",
            Self::ModifyWeight => "onModifyWeight",
            Self::Try => "onTry",
            Self::AfterUseItem => "onAfterUseItem",
            Self::AllyAfterUseItem => "onAllyAfterUseItem",
            Self::AllyFaint => "onAllyFaint",
            Self::Faint => "onFaint",
            Self::SourceAfterFaint => "onSourceAfterFaint",
            Self::Copy => "onCopy",
            Self::TryEatItem => "onTryEatItem",
            Self::FoeTryEatItem => "onFoeTryEatItem",
            Self::EatItem => "onEatItem",
            Self::Eat => "onEat",
            Self::TakeItem => "onTakeItem",
            Self::TryHeal => "onTryHeal",
            Self::SourceTryHeal => "onSourceTryHeal",
            Self::AfterSubDamage => "onAfterSubDamage",
            Self::DisableMove => "onDisableMove",
            Self::FoeDisableMove => "onFoeDisableMove",
            Self::TrapPokemon => "onTrapPokemon",
            Self::FoeTrapPokemon => "onFoeTrapPokemon",
            Self::MaybeTrapPokemon => "onMaybeTrapPokemon",
            Self::FoeMaybeTrapPokemon => "onFoeMaybeTrapPokemon",
            Self::LockMove => "onLockMove",
            Self::EmergencyExit => "onEmergencyExit",
            Self::SwitchOut => "onSwitchOut",
            Self::BasePower => "onBasePower",
            Self::AnyBasePower => "onAnyBasePower",
            Self::AllyBasePower => "onAllyBasePower",
            Self::SourceBasePower => "onSourceBasePower",
            Self::ModifyStab => "onModifySTAB",
            Self::ModifyAtk => "onModifyAtk",
            Self::ModifySpA => "onModifySpA",
            Self::SourceModifyAtk => "onSourceModifyAtk",
            Self::SourceModifySpA => "onSourceModifySpA",
            Self::ModifyDef => "onModifyDef",
            Self::ModifySpD => "onModifySpD",
            Self::ModifyDamage => "onModifyDamage",
            Self::SourceModifyDamage => "onSourceModifyDamage",
            Self::AnyModifyDamage => "onAnyModifyDamage",
            Self::ModifyAccuracy => "onModifyAccuracy",
            Self::SourceModifyAccuracy => "onSourceModifyAccuracy",
            Self::AnyAccuracy => "onAnyAccuracy",
            Self::SourceAccuracy => "onSourceAccuracy",
            Self::PrepareHit => "onPrepareHit",
        }
    }
}
