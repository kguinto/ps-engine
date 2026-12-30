//! What a change in the trace says: [`Change`], one for every write to the battle's state
//! that a step makes, and who Showdown lets see it ([`Visibility`]).
//!
//! Each change holds enough to make it again: [`BattleState::apply`] does, which the
//! parity checker's trace-consistency test uses to check that a step's changes, made on
//! the state before it, give the state after it. Only four things are left out, which
//! repeat what the step says elsewhere: the counts that name its rolls, the turn (the
//! `|turn|` line), how far the battle has got and the rest of a turn waiting for a switch
//! (where the step stopped). A change that sets a value is recorded only when it differs,
//! so a write of the same value, such as recording a Speed that hasn't changed, says
//! nothing. One that names an event, such as a switch, an item used up or a change of
//! forme, is recorded whenever it happens.
//!
//! Most changes are a value before and after. A few name what happened, and
//! [`BattleState::apply`] does it again from the state before: a Pokémon leaving the
//! field ([`Change::LeftField`]) loses everything that lasts only there at once, as
//! Showdown's `clearVolatile` does, [`Change::Fainted`] adds one to its side's count of
//! fainted Pokémon, and [`Change::Dragged`] writes nothing of its own; the writes around
//! them are recorded as they happen.
//!
//! [`BattleState::apply`]: crate::BattleState::apply

use crate::attacked_by::Attacker;
use crate::conditions::{ConditionValue, StartOrder, Status};
use crate::copied_boosts::ItemState;
use crate::current_ability_state::CurrentAbilityState;
use crate::last_move::MoveUsed;
use crate::pokemon::{FormeLasts, Trapping, Unseen};
use crate::pokemon_types::TypeChange;
use crate::reveal::Revealed;
use crate::trace::Holder;
use crate::{
    AbilityId, BoostStat, Effect, ItemHistory, ItemId, MoveId, MoveSlot, PokemonRef, Position,
    SideId, SpeciesId, StatsTable, StatusId, TurnHistory, TypeName,
};

/// A write to the battle's state, made through one of the engine's operations.
///
/// Like the other trace enums it's `#[non_exhaustive]`. The parity viewer still has to
/// word every change: its tests word one of each, from the `variant-examples` feature,
/// and fail on one that falls through to its catch-all.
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
    /// A Pokémon was given a status, in place of any it had.
    Status {
        /// Whose.
        pokemon: PokemonRef,
        /// The status.
        status: StatusId,
        /// The status, with its state.
        state: Status,
    },
    /// A Pokémon's status was cured or taken away.
    StatusCured {
        /// Whose.
        pokemon: PokemonRef,
        /// The status it had.
        status: StatusId,
    },
    /// A Pokémon fainted, which counts toward its side's total
    /// ([`Side::total_fainted`](crate::Side::total_fainted)). Its HP went to 0 before, and
    /// it leaves the field next ([`Change::LeftField`]).
    Fainted {
        /// Who, as it was before it left.
        pokemon: PokemonRef,
    },
    /// A move such as Roar dragged a Pokémon out, and another in, in its place. It writes
    /// nothing of its own: the switch comes before it ([`Change::Switched`]).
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
    /// An item was used up or eaten. What its holder keeps of it is a change of its own
    /// ([`Change::ItemHistory`]).
    ItemUsedUp {
        /// Whose.
        pokemon: PokemonRef,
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
        /// Its whole state now, or as it was when it ended.
        state: ConditionValue,
    },
    /// A Pokémon was given the status Showdown gives one that fainted on the field and is
    /// to be replaced (`fnt`), or lost it as it was. Either way it also clears the status
    /// it had, with no [`Change::StatusCured`]. Its status's start order stays, as
    /// Showdown's `statusState` isn't touched by setting `status` directly.
    MarkedFainted {
        /// Whose.
        pokemon: PokemonRef,
        /// Whether it has it now.
        marked: bool,
    },
    /// A Pokémon came onto the field in another's place, which swapped the two in their
    /// side's lineup.
    Switched {
        /// The one that was there, as it was before it left.
        out: PokemonRef,
        /// The one that came in.
        came_in: PokemonRef,
    },
    /// A Pokémon left the field, and lost what lasts only there: its stat stages and
    /// conditions, an ability it was given, a forme that lasts only while it's on the
    /// field, its last move and whether it worked, its attackers, and its recorded Speed,
    /// which goes back to its Speed stat. Showdown's `clearVolatile`.
    LeftField {
        /// Who, as it was before it left.
        pokemon: PokemonRef,
    },
    /// A Pokémon stayed in its slot but off the field as the battle ended, or as a switch
    /// request came before its switch back in: one Revival Blessing brought back where
    /// it fainted. It's back on the field once it leaves the slot to switch back in
    /// ([`Change::LeftField`]).
    OffFieldInSlot {
        /// Who.
        pokemon: PokemonRef,
    },
    /// A side's lineup was chosen at team preview, or two of its Pokémon on the field
    /// swapped places, as Ally Switch makes them.
    Lineup {
        /// Whose.
        side: SideId,
        /// The Pokémon it brought, by their place in the team, those on the field first.
        lineup: Vec<u8>,
    },
    /// A Pokémon transformed (`transform.rs`), and now has copies of its target's moves
    /// in place of its own, which it takes back as it leaves the field, as part of
    /// [`Change::LeftField`]. The rest of what it copied is recorded apart: its forme
    /// ([`Change::Forme`]), types, stats in battle, stages, conditions and ability.
    Transformed {
        /// Who.
        pokemon: PokemonRef,
        /// Its moves now.
        moves: Vec<MoveSlot>,
    },
    /// A Pokémon changed forme, as it does when it Mega Evolves. Its ability and recorded
    /// Speed change apart. Going back to its base forme as it leaves the field is part of
    /// [`Change::LeftField`].
    Forme {
        /// Whose, as it was before.
        pokemon: PokemonRef,
        /// The forme now.
        species: SpeciesId,
        /// Its types now.
        types: Vec<TypeName>,
        /// Its stats now.
        stats: StatsTable,
        /// Its base ability now: the forme's, if the change gave it the forme's ability, or
        /// the one it had.
        base_ability: AbilityId,
        /// How long the forme lasts.
        lasts: FormeLasts,
    },
    /// What effects have changed of a Pokémon's types, as Soak sets them and Forest's
    /// Curse adds one. Changing forme or leaving the field undoes it, as part of
    /// [`Change::Forme`] or [`Change::LeftField`].
    Types {
        /// Whose.
        pokemon: PokemonRef,
        /// Before.
        from: TypeChange,
        /// After.
        to: TypeChange,
    },
    /// Whether a Pokémon can Mega Evolve changed. Showdown takes it from every Pokémon on
    /// a side once one has, so it's a change of its own rather than part of
    /// [`Change::Forme`].
    CanMega {
        /// Whose.
        pokemon: PokemonRef,
        /// The forme it can Mega Evolve into now.
        to: Option<SpeciesId>,
    },
    /// What a Pokémon's ability keeps of its own: Showdown's `abilityState`.
    CurrentAbilityState {
        /// Whose.
        pokemon: PokemonRef,
        /// Before.
        from: CurrentAbilityState,
        /// After.
        to: CurrentAbilityState,
    },
    /// What a Pokémon's item keeps of its own: Showdown's `itemState`.
    ItemState {
        /// Whose.
        pokemon: PokemonRef,
        /// Before.
        from: ItemState,
        /// After.
        to: ItemState,
    },
    /// An item was lost without being used, as when an Air Balloon pops or a move takes
    /// it.
    ItemLost {
        /// Whose.
        pokemon: PokemonRef,
        /// The item.
        item: ItemId,
    },
    /// A Pokémon was given an item, as Trick gives one, or had one put back after a move
    /// that took it failed: Showdown's `setItem`, or a write to its `item`.
    ItemSet {
        /// Whose.
        pokemon: PokemonRef,
        /// The item before.
        from: Option<ItemId>,
        /// The item after.
        to: Option<ItemId>,
    },
    /// What a Pokémon keeps of the items it has held: the last it used, whether it used
    /// one this turn, and whether it has eaten a berry.
    ItemHistory {
        /// Whose.
        pokemon: PokemonRef,
        /// Before.
        from: ItemHistory,
        /// After.
        to: ItemHistory,
    },
    /// A Pokémon's Supersweet Syrup acted, which it can do once in a battle.
    SyrupTriggered {
        /// Whose.
        pokemon: PokemonRef,
    },
    /// A Pokémon's Battle Bond acted, which it can do once in a battle.
    BondTriggered {
        /// Whose.
        pokemon: PokemonRef,
    },
    /// A Pokémon's Zero to Hero said it changed forme, which it does once in a battle.
    HeroMessageDisplayed {
        /// Whose.
        pokemon: PokemonRef,
    },
    /// The number of the state of a Pokémon's ability, item or status
    /// (`effectOrder`).
    StartOrder {
        /// Whose.
        pokemon: PokemonRef,
        /// Which state.
        of: OrderOf,
        /// Before.
        from: StartOrder,
        /// After.
        to: StartOrder,
    },
    /// The battle handed out a number for an effect's state: the next it hands out is one
    /// more. Showdown's `battle.effectOrder`.
    Numbered {
        /// The number handed out.
        order: StartOrder,
    },
    /// A Pokémon's recorded Speed, which orders effects: Showdown's `pokemon.speed`.
    RecordedSpeed {
        /// Whose.
        pokemon: PokemonRef,
        /// Before.
        from: i32,
        /// After.
        to: i32,
    },
    /// A Pokémon's stats in battle, as Speed Swap and the splits change them: Showdown's
    /// `storedStats`. Its maximum HP doesn't change. Changing forme or leaving the field
    /// puts them back to its forme's, as part of [`Change::Forme`] or
    /// [`Change::LeftField`].
    StoredStats {
        /// Whose.
        pokemon: PokemonRef,
        /// Before.
        from: StatsTable,
        /// After.
        to: StatsTable,
    },
    /// The last move a Pokémon used.
    LastMove {
        /// Whose.
        pokemon: PokemonRef,
        /// Before.
        from: Option<MoveId>,
        /// After.
        to: Option<MoveId>,
    },
    /// The last move a Pokémon set out to use, with the type it had, which Conversion 2
    /// reads.
    LastMoveUsed {
        /// Whose.
        pokemon: PokemonRef,
        /// Before.
        from: Option<MoveUsed>,
        /// After.
        to: Option<MoveUsed>,
    },
    /// Where a Pokémon's last move was aimed, which Instruct aims it at again.
    LastMoveTarget {
        /// Whose.
        pokemon: PokemonRef,
        /// Before.
        from: Option<Position>,
        /// After.
        to: Option<Position>,
    },
    /// The move used last in the battle, by anyone, which Copycat uses.
    BattleLastMove {
        /// Before.
        from: Option<MoveId>,
        /// After.
        to: Option<MoveId>,
    },
    /// What a Pokémon keeps of what happened to it this turn and last: how its moves
    /// went, the HP it was left with, and whether its stats were raised or lowered.
    TurnHistory {
        /// Whose.
        pokemon: PokemonRef,
        /// Before.
        from: TurnHistory,
        /// After.
        to: TurnHistory,
    },
    /// How many times attacks have hit a Pokémon since it came in: Showdown's
    /// `timesAttacked`.
    TimesAttacked {
        /// Whose.
        pokemon: PokemonRef,
        /// Before.
        from: u16,
        /// After.
        to: u16,
    },
    /// How many turns a Pokémon has ended on the field since it came in: Showdown's
    /// `activeTurns`.
    ActiveTurns {
        /// Whose.
        pokemon: PokemonRef,
        /// Before.
        from: u16,
        /// After.
        to: u16,
    },
    /// How many moves a Pokémon has set out to use since it came in: Showdown's
    /// `activeMoveActions`.
    ActiveMoveActions {
        /// Whose.
        pokemon: PokemonRef,
        /// Before.
        from: u16,
        /// After.
        to: u16,
    },
    /// Whether one of a Pokémon's moves has been used since it came in.
    MoveUsed {
        /// Whose.
        pokemon: PokemonRef,
        /// The move.
        id: MoveId,
        /// Whether it has, now.
        used: bool,
    },
    /// Whether one of a Pokémon's moves is disabled.
    Disabled {
        /// Whose.
        pokemon: PokemonRef,
        /// The move.
        id: MoveId,
        /// Whether it's disabled, now.
        disabled: bool,
        /// Whether its player isn't told, now.
        hidden: bool,
    },
    /// Whether a Pokémon can switch out this turn.
    Trapped {
        /// Whose.
        pokemon: PokemonRef,
        /// Before.
        from: Trapping,
        /// After.
        to: Trapping,
    },
    /// What a Pokémon's player isn't told while it's the last on its side's field.
    Unseen {
        /// Whose.
        pokemon: PokemonRef,
        /// Before.
        from: Unseen,
        /// After.
        to: Unseen,
    },
    /// Who has attacked a Pokémon: Showdown's `attackedBy`.
    AttackedBy {
        /// Whose.
        pokemon: PokemonRef,
        /// Its attackers now, oldest first.
        attackers: Vec<Attacker>,
    },
    /// What refused choices have shown a side's player in the current decision.
    Revealed {
        /// Whose.
        side: SideId,
        /// What has been shown, now.
        revealed: Revealed,
    },
}

/// Which of a Pokémon's states is numbered, in [`Change::StartOrder`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum OrderOf {
    /// Its ability's.
    Ability,
    /// Its item's.
    Item,
    /// Its status's.
    Status,
}

/// Who Showdown lets see a change: the widest audience it gives it. They're in order,
/// from everyone to nobody.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Visibility {
    /// Everyone, in the log: HP, stat stages, status, fainting, switching, a change of
    /// forme, abilities, items and most conditions.
    Log,
    /// Only its Pokémon's player, in Showdown's request: PP, disabled moves, being
    /// trapped, what the last Pokémon on the field isn't told, whether it can Mega
    /// Evolve, the lineup and what refused choices showed.
    Player,
    /// Nobody: notes Showdown keeps for later checks, such as the recorded Speed, the
    /// last move, whether it worked, attackers, the ability's own state, turns on the
    /// field, the numbers of effects' states, and the silent conditions: those none of
    /// whose own handlers writes a line, such as `stall`.
    Internal,
}

impl Change {
    /// Who Showdown lets see it.
    #[must_use]
    pub const fn visibility(&self) -> Visibility {
        match self {
            Self::Boost { .. }
            | Self::Hp { .. }
            | Self::Status { .. }
            | Self::StatusCured { .. }
            | Self::Fainted { .. }
            | Self::MarkedFainted { .. }
            | Self::Dragged { .. }
            | Self::Switched { .. }
            | Self::LeftField { .. }
            | Self::OffFieldInSlot { .. }
            | Self::Forme { .. }
            | Self::Transformed { .. }
            | Self::Types { .. }
            | Self::Ability { .. }
            | Self::ItemUsedUp { .. }
            | Self::ItemLost { .. }
            | Self::ItemSet { .. } => Visibility::Log,
            // Each condition says, as some are silent, such as `stall`.
            Self::Condition { state, .. } => state.visibility(),
            Self::Pp { .. }
            | Self::Disabled { .. }
            | Self::Trapped { .. }
            | Self::Unseen { .. }
            | Self::CanMega { .. }
            | Self::Lineup { .. }
            | Self::Revealed { .. } => Visibility::Player,
            Self::CurrentAbilityState { .. }
            | Self::ItemState { .. }
            | Self::ItemHistory { .. }
            | Self::SyrupTriggered { .. }
            | Self::BondTriggered { .. }
            | Self::HeroMessageDisplayed { .. }
            | Self::StartOrder { .. }
            | Self::Numbered { .. }
            | Self::RecordedSpeed { .. }
            | Self::StoredStats { .. }
            | Self::LastMove { .. }
            | Self::LastMoveTarget { .. }
            | Self::LastMoveUsed { .. }
            | Self::BattleLastMove { .. }
            | Self::TurnHistory { .. }
            | Self::TimesAttacked { .. }
            | Self::ActiveTurns { .. }
            | Self::ActiveMoveActions { .. }
            | Self::MoveUsed { .. }
            | Self::AttackedBy { .. } => Visibility::Internal,
        }
    }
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
