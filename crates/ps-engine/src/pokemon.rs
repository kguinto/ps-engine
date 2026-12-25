//! A Pokémon in a battle: what it was entered with, worked out once when the battle is
//! set up, and what changes as the battle goes on.
//!
//! Its stats and PP follow Champions' rules (`stats.rs`). Its name is Showdown's: the
//! nickname or the base species, cut to 20 UTF-16 units.
//!
//! Its nature and Stat Points are kept so that its stats can be worked out again when it
//! changes forme (`forme_change.rs`). A forme that lasts only while it's on the field
//! keeps the one it goes back to as it leaves, as Showdown's `baseSpecies` and
//! `baseStoredStats` do: Showdown's `clearVolatile` sets its species back to its base
//! species. Its details (in the log and the request) show only the forme it has for the
//! rest of the battle, as Showdown's `details` do. Whether it can Mega Evolve
//! is settled when the battle is set up, from the item it starts with, as Showdown's
//! `canMegaEvo` is: losing the item later doesn't change it.
//!
//! It keeps the numbers Showdown gives the states of its ability, item and status
//! (`StartOrder`), which outlive them as Showdown's do: a Pokémon that leaves the field
//! keeps its ability's, and one that faints keeps its status's. Which change hands out a
//! number is in `numbering.rs`.

use ps_data::{Patch, Species};
use serde::{Deserialize, Serialize};

use crate::attacked_by::Attacker;
use crate::conditions::{Conditions, StartOrder, Status, Volatile, Writer};
use crate::copied_boosts::{CopiedBoosts, ItemState};
use crate::item_history::ItemHistory;
use crate::spec::SpecProblem;
use crate::turn_history::TurnHistory;
use crate::{
    AbilityId, Boosts, Gender, ItemId, MoveId, NatureId, PokemonSet, Position, SpeciesId,
    StatsTable, StatusId, TypeName, mega, stats,
};

/// A Pokémon in a battle.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a separate flag of Showdown's, such as `syrupTriggered` and `bondTriggered`"
)]
pub struct Pokemon {
    name: String,
    species: SpeciesId,
    /// The species it was entered as, Showdown's `set.species`, which Beat Up asks;
    /// `None` in states saved before it was kept, which then go by its species.
    #[serde(default)]
    entered_species: Option<SpeciesId>,
    types: Vec<TypeName>,
    /// The forme it goes back to as it leaves the field, while it has one that lasts only
    /// until then; `None` while its forme is its base forme.
    #[serde(default)]
    base_forme: Option<Forme>,
    gender: Gender,
    shiny: bool,
    base_ability: AbilityId,
    ability: AbilityId,
    /// What its ability keeps of its own: Showdown's `abilityState`. Changing ability or
    /// leaving the field clears it.
    #[serde(default)]
    pub(crate) ability_state: AbilityState,
    item: Option<ItemId>,
    /// What its item keeps of its own: Showdown's `itemState` (`copied_boosts.rs`).
    /// Changing or losing its item, or leaving the field, clears it.
    #[serde(default)]
    pub(crate) item_state: ItemState,
    /// What it keeps of the items it has held (`item_history.rs`).
    #[serde(default)]
    item_history: ItemHistory,
    /// Whether its Supersweet Syrup has acted in this battle: Showdown's `syrupTriggered`,
    /// which lasts through switching out and changes of ability.
    #[serde(default)]
    syrup_triggered: bool,
    /// Whether its Battle Bond has acted in this battle: Showdown's `bondTriggered`,
    /// which lasts through switching out and changes of ability.
    #[serde(default)]
    bond_triggered: bool,
    nature: NatureId,
    stat_points: StatsTable,
    stats: StatsTable,
    hp: u16,
    status: Option<Status>,
    boosts: Boosts,
    recorded_speed: i32,
    moves: Vec<MoveSlot>,
    last_move: Option<MoveId>,
    /// Where its last move was aimed, which Instruct aims it at again: Showdown's
    /// `lastMoveTargetLoc` (`last_move.rs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    last_move_target: Option<Position>,
    /// What it keeps of what happened to it this turn and last (`turn_history.rs`).
    #[serde(default)]
    turn_history: TurnHistory,
    /// How many times attacks have hit it since it last came in (`attack.rs`).
    #[serde(default)]
    times_attacked: u16,
    active_turns: u16,
    /// How many moves it has set out to use since it last came in (`use_move.rs`).
    #[serde(default)]
    active_move_actions: u16,
    volatiles: Conditions<Volatile>,
    ability_order: StartOrder,
    item_order: StartOrder,
    status_order: StartOrder,
    can_mega: Option<SpeciesId>,
    pub(crate) unseen: Unseen,
    marked_fainted: bool,
    pub(crate) trapped: Trapping,
    /// Who has attacked it, oldest first (`attacked_by.rs`).
    #[serde(default)]
    attacked_by: Vec<Attacker>,
}

/// A forme as a Pokémon has it: its species, the types and the stats it gives.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Forme {
    species: SpeciesId,
    types: Vec<TypeName>,
    stats: StatsTable,
}

/// How long a change of forme lasts: Showdown's `isPermanent`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FormeLasts {
    /// For the rest of the battle, as Mega Evolution does: it becomes the Pokémon's base
    /// forme, which its details show.
    RestOfBattle,
    /// Until the Pokémon leaves the field, as Stance Change's formes do: it then goes back
    /// to its base forme.
    WhileOnField,
}

/// Whether a Pokémon can't switch out this turn, worked out as the turn starts
/// (`options/restrictions.rs`). Showdown's `trapped`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Trapping {
    /// It can switch out.
    #[default]
    No,
    /// It can't, but if it's the last Pokémon on its side's field its player isn't told
    /// until they try, as with a foe's Shadow Tag. Showdown's `'hidden'`.
    Hidden,
    /// It can't, and its player is told, as when it has to recharge. Showdown's `true`.
    Openly,
}

/// What its player isn't told while it's the last Pokémon on its side's field, as
/// Showdown's `maybeDisabled`, `maybeLocked` and `maybeTrapped`. The request says only
/// that something might be so (`options.rs`), and a refused choice can show it
/// (`reveal.rs`). They're worked out as each turn starts (`options/restrictions.rs`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unseen {
    /// Some of its moves might be disabled: those disabled with [`MoveSlot::hidden`].
    pub maybe_disabled: bool,
    /// It might be locked into a move.
    pub maybe_locked: bool,
    /// It might not be able to switch out.
    pub maybe_trapped: bool,
}

/// One of a Pokémon's moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoveSlot {
    /// The move.
    pub id: MoveId,
    /// PP left.
    pub pp: u8,
    /// Maximum PP.
    pub max_pp: u8,
    /// It can't be chosen this turn.
    pub disabled: bool,
    /// It's disabled, but its player isn't told while it's the last Pokémon on its
    /// side's field, as when a foe's Imprison blocks it (Showdown's `disabled:
    /// 'hidden'`).
    pub hidden: bool,
    /// It has been used since its Pokémon last came in.
    pub used: bool,
}

impl MoveSlot {
    /// Whether it can be used this turn: it has PP left and isn't disabled, whether or not
    /// its player is told. Showdown's `getMoves` lists a Pokémon's moves only if one is.
    pub(crate) const fn usable(&self) -> bool {
        self.pp > 0 && !self.disabled
    }
}

/// What a Pokémon's ability keeps of its own, as Showdown's `abilityState`, for the
/// abilities that need it.
#[allow(
    clippy::struct_excessive_bools,
    reason = "each is a different ability's own state, not states of one thing"
)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AbilityState {
    /// Whether the ability has started, for one whose state says so: Trace's `seek`,
    /// waiting for something to copy, and Unnerve's `unnerved`.
    #[serde(default)]
    pub seeking: bool,
    /// Whether Ripen has seen its holder eat a berry that halves a hit, and is waiting to
    /// halve that hit again: Ripen's `berryWeaken`.
    #[serde(default)]
    pub berry_weaken: bool,
    /// How many more ends of turn Slow Start halves its holder's Attack and Speed for, or
    /// Cud Chew waits before eating its berry again: Showdown's `counter`. 0 once it has
    /// worn off.
    #[serde(default)]
    pub counter: u8,
    /// How many of its side's Pokémon had fainted as Supreme Overlord started, up to 5:
    /// Showdown's `fallen`. 0 if none had.
    #[serde(default)]
    pub fallen: u8,
    /// Whether Disguise has taken a hit, and is waiting to change its holder into its
    /// busted forme: Disguise's `busted`.
    #[serde(default)]
    pub busted: bool,
    /// The berry Cud Chew will eat again: Showdown's `berry`.
    #[serde(default)]
    pub berry: Option<ItemId>,
    /// The raises Opportunist has copied from foes and not yet made, once it has seen a
    /// foe's stats change, even if none was a raise: Showdown's `boosts`
    /// (`copied_boosts.rs`).
    #[serde(default)]
    pub copied: Option<CopiedBoosts>,
    /// Whether Berserk's holder has been hurt by a move that hits once, and Berserk is
    /// waiting for the move to be done before letting it eat a berry that heals:
    /// Showdown's `checkedBerserk` set to `false`.
    #[serde(default)]
    pub berserk_waiting: bool,
}

impl AbilityState {
    /// Nothing kept, as an ability starts.
    pub const NONE: Self = Self {
        seeking: false,
        berry_weaken: false,
        counter: 0,
        fallen: 0,
        busted: false,
        berry: None,
        copied: None,
        berserk_waiting: false,
    };
}
impl Pokemon {
    pub(crate) fn new(set: &PokemonSet, patch: &Patch) -> Result<Self, SpecProblem> {
        let species = find_species(set.species, patch)?;
        if !patch.abilities.contains_key(set.ability.as_str()) {
            return Err(SpecProblem::Ability(set.ability));
        }
        if let Some(item) = set.item
            && !patch.items.contains_key(item.as_str())
        {
            return Err(SpecProblem::Item(item));
        }
        let nature = patch
            .natures
            .get(set.nature.as_str())
            .ok_or(SpecProblem::Nature(set.nature))?;
        if !(1..=4).contains(&set.moves.len()) {
            return Err(SpecProblem::MoveCount(set.moves.len()));
        }
        let moves = set
            .moves
            .iter()
            .map(|&id| {
                let data = patch.moves.get(id.as_str()).ok_or(SpecProblem::Move(id))?;
                let max_pp = stats::max_pp(data);
                Ok(MoveSlot {
                    id,
                    pp: max_pp,
                    max_pp,
                    disabled: false,
                    hidden: false,
                    used: false,
                })
            })
            .collect::<Result<_, _>>()?;
        let gender = set
            .gender
            .or(species.gender)
            .ok_or(SpecProblem::MissingGender)?;
        let stats = stats::stats(&species.base_stats, &set.stat_points, nature);
        let can_mega = set
            .item
            .and_then(|item| mega::forme(patch, &species.name, item));
        Ok(Self {
            name: name(set, species),
            species: set.species,
            entered_species: Some(set.species),
            types: species.types.clone(),
            base_forme: None,
            gender,
            shiny: set.shiny,
            base_ability: set.ability,
            ability: set.ability,
            ability_state: AbilityState::NONE,
            item: set.item,
            item_state: ItemState::NONE,
            item_history: ItemHistory::default(),
            syrup_triggered: false,
            bond_triggered: false,
            nature: set.nature,
            stat_points: set.stat_points,
            hp: stats.hp,
            status: None,
            boosts: Boosts::default(),
            // Showdown starts it at the Speed stat, before anything can change it.
            recorded_speed: i32::from(stats.spe),
            stats,
            moves,
            last_move: None,
            last_move_target: None,
            turn_history: TurnHistory::default(),
            times_attacked: 0,
            active_turns: 0,
            active_move_actions: 0,
            volatiles: Conditions::new(),
            ability_order: StartOrder::NONE,
            item_order: StartOrder::NONE,
            status_order: StartOrder::NONE,
            can_mega,
            unseen: Unseen::default(),
            marked_fainted: false,
            trapped: Trapping::No,
            attacked_by: Vec::new(),
        })
    }

    /// Its nickname, or its species name if it has none.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Its species and forme.
    #[must_use]
    pub const fn species(&self) -> SpeciesId {
        self.species
    }

    /// The species it was entered as, whatever forme it has changed into since, as by
    /// Mega Evolution: Showdown's `set.species`.
    #[must_use]
    pub fn entered_species(&self) -> SpeciesId {
        self.entered_species.unwrap_or(self.species)
    }

    /// The forme it has for the rest of the battle, which its details show: Showdown's
    /// base species. It differs from [`species`](Self::species) only while it has a forme
    /// that lasts until it leaves the field.
    #[must_use]
    pub fn base_species(&self) -> SpeciesId {
        self.base_forme
            .as_ref()
            .map_or(self.species, |base| base.species)
    }

    /// Its types.
    #[must_use]
    pub fn types(&self) -> &[TypeName] {
        &self.types
    }

    /// Its gender.
    #[must_use]
    pub const fn gender(&self) -> Gender {
        self.gender
    }

    /// Whether it's shiny.
    #[must_use]
    pub const fn shiny(&self) -> bool {
        self.shiny
    }

    /// The ability it has when nothing in the battle has given it another: the one it was
    /// entered with, or its Mega forme's once it has Mega Evolved.
    #[must_use]
    pub const fn base_ability(&self) -> AbilityId {
        self.base_ability
    }

    /// Its ability now.
    #[must_use]
    pub const fn ability(&self) -> AbilityId {
        self.ability
    }

    /// Its item.
    #[must_use]
    pub const fn item(&self) -> Option<ItemId> {
        self.item
    }

    /// The last item it used up or ate, until something takes it back.
    #[must_use]
    pub const fn last_item(&self) -> Option<ItemId> {
        self.item_history.last
    }

    /// What it keeps of the items it has held: the last it used, whether it used one
    /// this turn, and whether it has eaten a berry.
    #[must_use]
    pub const fn item_history(&self) -> ItemHistory {
        self.item_history
    }

    /// Whether its Supersweet Syrup has acted in this battle, so it won't again.
    #[must_use]
    pub const fn syrup_triggered(&self) -> bool {
        self.syrup_triggered
    }

    /// Whether its Battle Bond has acted in this battle, so it won't again.
    #[must_use]
    pub const fn bond_triggered(&self) -> bool {
        self.bond_triggered
    }

    /// Maximum HP and its other stats, without changes from battle.
    #[must_use]
    pub const fn stats(&self) -> &StatsTable {
        &self.stats
    }

    /// HP left; 0 means it has fainted.
    #[must_use]
    pub const fn hp(&self) -> u16 {
        self.hp
    }

    /// Its status condition.
    #[must_use]
    pub const fn status(&self) -> Option<StatusId> {
        match self.status {
            Some(status) => Some(status.status_id()),
            None => None,
        }
    }

    /// Its status condition, with its state.
    #[must_use]
    pub const fn status_condition(&self) -> Option<&Status> {
        self.status.as_ref()
    }

    /// How far each stat has been raised or lowered.
    #[must_use]
    pub const fn boosts(&self) -> &Boosts {
        &self.boosts
    }

    /// Its Speed the last time it was recorded, which decides the order of effects.
    /// It lags behind changes to its Speed until the next time it's recorded, as in
    /// Showdown, where it's `pokemon.speed`. Trick Room makes it negative.
    #[must_use]
    pub const fn recorded_speed(&self) -> i32 {
        self.recorded_speed
    }

    /// Its moves.
    #[must_use]
    pub fn moves(&self) -> &[MoveSlot] {
        &self.moves
    }

    /// The last move it used, if it has used one since it came in.
    #[must_use]
    pub const fn last_move(&self) -> Option<MoveId> {
        self.last_move
    }

    /// Where its last move was aimed, if it was aimed at a position.
    #[must_use]
    pub const fn last_move_target(&self) -> Option<Position> {
        self.last_move_target
    }

    /// What it keeps of what happened to it this turn and last: how its moves went,
    /// whether it lost HP, and whether its stats were raised or lowered.
    #[must_use]
    pub const fn turn_history(&self) -> TurnHistory {
        self.turn_history
    }

    /// How many times attacks have hit it since it last came in, which Rage Fist
    /// counts: Showdown's `timesAttacked`, which Champions clears as it leaves the field.
    /// A multi-hit attack counts each hit.
    #[must_use]
    pub const fn times_attacked(&self) -> u16 {
        self.times_attacked
    }

    /// How many turns it has ended on the field since it last came in. Showdown's
    /// `activeTurns`.
    #[must_use]
    pub const fn active_turns(&self) -> u16 {
        self.active_turns
    }

    /// How many moves it has set out to use since it last came in, whether or not they
    /// were used: Showdown's `activeMoveActions`, counted as each move action starts,
    /// before anything can stop it. A recharge counts too; Mega Evolving doesn't.
    #[must_use]
    pub const fn active_move_actions(&self) -> u16 {
        self.active_move_actions
    }

    /// The conditions on it alone, such as Helping Hand's, in the order they started.
    #[must_use]
    pub const fn volatiles(&self) -> &Conditions<Volatile> {
        &self.volatiles
    }

    /// When the state of its ability was made: Showdown's `abilityState.effectOrder`.
    #[must_use]
    pub const fn ability_order(&self) -> StartOrder {
        self.ability_order
    }

    /// When the state of its item was made: Showdown's `itemState.effectOrder`. It's
    /// [`StartOrder::NONE`] while it has no item.
    #[must_use]
    pub const fn item_order(&self) -> StartOrder {
        self.item_order
    }

    /// When the state of its status was last made: Showdown's `statusState.effectOrder`.
    /// It stays when the Pokémon faints, as Showdown's does, and goes back to
    /// [`StartOrder::NONE`] when its status is cured.
    #[must_use]
    pub const fn status_order(&self) -> StartOrder {
        self.status_order
    }

    pub(crate) const fn set_ability_order(&mut self, order: StartOrder) {
        self.ability_order = order;
    }

    pub(crate) const fn set_item_order(&mut self, order: StartOrder) {
        self.item_order = order;
    }

    pub(crate) const fn set_status_order(&mut self, order: StartOrder) {
        self.status_order = order;
    }

    /// Whether its status is Showdown's `fnt`, which Showdown gives a fainted Pokémon on
    /// the field once it's to be replaced, in place of any other status, until it is.
    #[must_use]
    pub const fn marked_fainted(&self) -> bool {
        self.marked_fainted
    }

    /// Marks it fainted, waiting to be replaced, or takes the mark away as it's replaced.
    /// Either way it loses any other status: Showdown sets `fnt` in its place, and empties
    /// it as the Pokémon is replaced.
    pub(crate) const fn set_marked_fainted(&mut self, marked: bool) {
        self.status = None;
        self.marked_fainted = marked;
    }

    /// The forme it can Mega Evolve into, or `None` if it can't, or can't any more because
    /// a Pokémon on its side already has.
    #[must_use]
    pub const fn can_mega_evolve(&self) -> Option<SpeciesId> {
        self.can_mega
    }

    pub(crate) const fn set_can_mega(&mut self, to: Option<SpeciesId>) {
        self.can_mega = to;
    }

    /// The stats it would have in another forme, as Showdown's `setSpecies` works them
    /// out, keeping its HP: Showdown only works out the new maximum HP for a forme that
    /// lasts the rest of the battle, and the caller checks that it doesn't change.
    pub(crate) fn forme_stats(&self, species: SpeciesId, patch: &Patch) -> StatsTable {
        let data = patch.pokedex[species.data_id()];
        let nature = patch.natures[self.nature.as_str()];
        let stats = stats::stats(&data.base_stats, &self.stat_points, nature);
        StatsTable {
            hp: self.stats.hp,
            ..stats
        }
    }

    /// Changes it into another forme: its species, types, stats and base ability. One that
    /// lasts the rest of the battle becomes its base forme; one that lasts while it's on
    /// the field keeps the base forme to go back to. Its ability and recorded Speed are
    /// changed apart.
    pub(crate) fn set_forme(
        &mut self,
        species: SpeciesId,
        types: &[TypeName],
        stats: StatsTable,
        base_ability: AbilityId,
        lasts: FormeLasts,
    ) {
        match lasts {
            FormeLasts::RestOfBattle => self.base_forme = None,
            FormeLasts::WhileOnField => {
                if self.base_forme.is_none() {
                    self.base_forme = Some(Forme {
                        species: self.species,
                        types: self.types.clone(),
                        stats: self.stats,
                    });
                }
            }
        }
        self.species = species;
        self.types = types.to_vec();
        self.stats = stats;
        self.base_ability = base_ability;
    }

    /// Its conditions, to change: only `conditions/` can make the [`Writer`] it takes.
    pub(crate) const fn volatiles_mut(&mut self, _: Writer) -> &mut Conditions<Volatile> {
        &mut self.volatiles
    }

    /// Who has attacked it, oldest first (`attacked_by.rs`).
    pub(crate) fn attacked_by(&self) -> &[Attacker] {
        &self.attacked_by
    }

    pub(crate) fn set_attacked_by(&mut self, attackers: Vec<Attacker>) {
        self.attacked_by = attackers;
    }

    pub(crate) const fn set_ability_state(&mut self, state: AbilityState) {
        self.ability_state = state;
    }

    pub(crate) const fn set_trapped(&mut self, trapped: Trapping) {
        self.trapped = trapped;
    }

    pub(crate) const fn set_unseen(&mut self, unseen: Unseen) {
        self.unseen = unseen;
    }

    pub(crate) const fn set_ability(&mut self, ability: AbilityId) {
        self.ability = ability;
        self.ability_state = AbilityState::NONE;
    }

    pub(crate) const fn set_last_move(&mut self, id: Option<MoveId>) {
        self.last_move = id;
    }

    pub(crate) const fn set_last_move_target(&mut self, at: Option<Position>) {
        self.last_move_target = at;
    }

    pub(crate) const fn set_turn_history(&mut self, history: TurnHistory) {
        self.turn_history = history;
    }

    pub(crate) const fn set_times_attacked(&mut self, times: u16) {
        self.times_attacked = times;
    }

    pub(crate) const fn set_active_turns(&mut self, turns: u16) {
        self.active_turns = turns;
    }

    pub(crate) const fn set_active_move_actions(&mut self, actions: u16) {
        self.active_move_actions = actions;
    }

    /// Loses what lasts only while it's on the field, as it leaves: Showdown's
    /// `clearVolatile`. Its ability goes back to the one it normally has, its forme to its
    /// base forme, and its recorded Speed to its Speed stat, as Showdown's `setSpecies`
    /// sets it. It loses its conditions, so it takes a [`Writer`], which only
    /// `conditions/` can make.
    pub(crate) fn leave_field(&mut self, _: Writer) {
        self.boosts = Boosts::default();
        self.volatiles = Conditions::new();
        self.ability = self.base_ability;
        self.ability_state = AbilityState::NONE;
        self.item_state = ItemState::NONE;
        if let Some(base) = self.base_forme.take() {
            self.species = base.species;
            self.types = base.types;
            self.stats = base.stats;
        }
        self.last_move = None;
        self.turn_history = TurnHistory::default();
        self.times_attacked = 0;
        self.item_history.used_this_turn = false;
        self.recorded_speed = i32::from(self.stats.spe);
        self.attacked_by.clear();
    }

    pub(crate) const fn set_recorded_speed(&mut self, speed: i32) {
        self.recorded_speed = speed;
    }

    pub(crate) const fn set_hp(&mut self, hp: u16) {
        self.hp = hp;
    }

    /// Its status, which only `state/writes/status.rs` can change.
    pub(crate) const fn status_mut(&mut self) -> &mut Option<Status> {
        &mut self.status
    }

    pub(crate) const fn boosts_mut(&mut self) -> &mut Boosts {
        &mut self.boosts
    }

    pub(crate) fn moves_mut(&mut self) -> &mut [MoveSlot] {
        &mut self.moves
    }

    /// Takes its item away, used up, taken or popped. What it keeps of its items is
    /// written apart (`item_history.rs`).
    pub(crate) const fn lose_item(&mut self) {
        self.item = None;
        self.item_state = ItemState::NONE;
    }

    /// Gives it an item, or takes its item away.
    pub(crate) const fn set_item(&mut self, item: Option<ItemId>) {
        self.item = item;
        self.item_state = ItemState::NONE;
    }

    /// Sets what its item keeps of its own (`copied_boosts.rs`).
    pub(crate) const fn set_item_state(&mut self, state: ItemState) {
        self.item_state = state;
    }

    pub(crate) const fn set_item_history(&mut self, history: ItemHistory) {
        self.item_history = history;
    }

    pub(crate) const fn set_syrup_triggered(&mut self) {
        self.syrup_triggered = true;
    }

    pub(crate) const fn set_bond_triggered(&mut self) {
        self.bond_triggered = true;
    }
}

fn find_species(id: SpeciesId, patch: &Patch) -> Result<&'static Species, SpecProblem> {
    let data_id = id.data_id();
    let species = *patch.pokedex.get(data_id).ok_or(SpecProblem::Species(id))?;
    let exists = data_id == id.as_str()
        || species
            .cosmetic_formes
            .iter()
            .flatten()
            .any(|name| ps_data::to_id(name) == id.as_str());
    if exists {
        Ok(species)
    } else {
        Err(SpecProblem::Species(id))
    }
}

/// Showdown's name for a Pokémon: the nickname or the base species, cut to 20
/// UTF-16 units, which is how JavaScript counts.
///
/// Showdown can cut a character such as an emoji in half. Rust's text can't hold
/// half a character, so this leaves it out.
fn name(set: &PokemonSet, species: &Species) -> String {
    let full = set
        .nickname
        .as_deref()
        .filter(|name| !name.is_empty())
        .or(species.base_species.as_deref())
        .unwrap_or(&species.name);
    let mut length = 0;
    full.chars()
        .take_while(|c| {
            length += c.len_utf16();
            length <= 20
        })
        .collect()
}
