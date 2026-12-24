//! A Pokémon in a battle: what it was entered with, worked out once when the battle is
//! set up, and what changes as the battle goes on.
//!
//! Its stats and PP follow Champions' rules (`stats.rs`). Its name is Showdown's: the
//! nickname or the base species, cut to 20 UTF-16 units.
//!
//! Its nature and Stat Points are kept so that its stats can be worked out again when it
//! changes forme for good, as when it Mega Evolves (`mega.rs`). Whether it can Mega Evolve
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
use crate::conditions::{Conditions, StartOrder, Status, Volatile};
use crate::spec::SpecProblem;
use crate::{
    AbilityId, Boosts, Gender, ItemId, MoveId, NatureId, PokemonSet, SpeciesId, StatsTable,
    StatusId, TypeName, mega, stats,
};

/// A Pokémon in a battle.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pokemon {
    name: String,
    species: SpeciesId,
    types: Vec<TypeName>,
    gender: Gender,
    shiny: bool,
    base_ability: AbilityId,
    ability: AbilityId,
    /// What its ability keeps of its own: Showdown's `abilityState`. Changing ability or
    /// leaving the field clears it.
    #[serde(default)]
    pub(crate) ability_state: AbilityState,
    item: Option<ItemId>,
    last_item: Option<ItemId>,
    nature: NatureId,
    stat_points: StatsTable,
    stats: StatsTable,
    hp: u16,
    status: Option<Status>,
    boosts: Boosts,
    recorded_speed: i32,
    moves: Vec<MoveSlot>,
    last_move: Option<MoveId>,
    #[serde(default)]
    move_worked: MoveWorked,
    active_turns: u16,
    volatiles: Conditions<Volatile>,
    ability_order: StartOrder,
    item_order: StartOrder,
    status_order: StartOrder,
    can_mega: Option<SpeciesId>,
    pub(crate) unseen: Unseen,
    marked_fainted: bool,
    pub(crate) trapped: Trapped,
    /// Who has attacked it, oldest first (`attacked_by.rs`).
    #[serde(default)]
    attacked_by: Vec<Attacker>,
}

/// Whether a Pokémon's moves worked, this turn and last, as far as whether Showdown's
/// `moveThisTurnResult` and `moveLastTurnResult` are truthy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct MoveWorked {
    this_turn: bool,
    last_turn: bool,
}

/// Whether a Pokémon can't switch out this turn, worked out as the turn starts
/// (`trapping.rs`). Showdown's `trapped`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Trapped {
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
/// that something might be so (`ask.rs`), and a refused choice can show it
/// (`reveal.rs`). They're worked out as each turn starts (`next_turn.rs`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Unseen {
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
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct AbilityState {
    /// Whether the ability has started, for one whose state says so: Trace's `seek`,
    /// waiting for something to copy, and Unnerve's `unnerved`.
    #[serde(default)]
    pub seeking: bool,
    /// Whether Ripen has seen its holder eat a berry that halves a hit, and is waiting to
    /// halve that hit again: Ripen's `berryWeaken`.
    #[serde(default)]
    pub berry_weaken: bool,
}

impl AbilityState {
    /// Nothing kept, as an ability starts.
    pub const NONE: Self = Self {
        seeking: false,
        berry_weaken: false,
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
            types: species.types.clone(),
            gender,
            shiny: set.shiny,
            base_ability: set.ability,
            ability: set.ability,
            ability_state: AbilityState::NONE,
            item: set.item,
            last_item: None,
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
            move_worked: MoveWorked::default(),
            active_turns: 0,
            volatiles: Conditions::new(),
            ability_order: StartOrder::NONE,
            item_order: StartOrder::NONE,
            status_order: StartOrder::NONE,
            can_mega,
            unseen: Unseen::default(),
            marked_fainted: false,
            trapped: Trapped::No,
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

    /// The last item it used up.
    #[must_use]
    pub const fn last_item(&self) -> Option<ItemId> {
        self.last_item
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

    /// Whether the move it used last turn worked, which Metronome asks: Showdown's
    /// `moveLastTurnResult`.
    #[must_use]
    pub const fn move_worked_last_turn(&self) -> bool {
        self.move_worked.last_turn
    }

    /// How many turns it has ended on the field since it last came in. Showdown's
    /// `activeTurns`.
    #[must_use]
    pub const fn active_turns(&self) -> u16 {
        self.active_turns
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

    /// Marks it fainted, waiting to be replaced.
    pub(crate) const fn mark_fainted(&mut self) {
        self.status = None;
        self.marked_fainted = true;
    }

    /// Takes away its status as a fainted Pokémon is replaced: Showdown empties it then.
    pub(crate) const fn clear_fainted_status(&mut self) {
        self.status = None;
        self.marked_fainted = false;
    }

    /// The forme it can Mega Evolve into, or `None` if it can't, or can't any more because
    /// a Pokémon on its side already has.
    #[must_use]
    pub const fn can_mega_evolve(&self) -> Option<SpeciesId> {
        self.can_mega
    }

    /// Stops it Mega Evolving, once a Pokémon on its side has.
    pub(crate) const fn lose_mega_evolution(&mut self) {
        self.can_mega = None;
    }

    /// Changes it into another forme for the rest of the battle, as Showdown's
    /// `formeChange` does when it's permanent: its species, types and stats become the
    /// forme's, and its ability becomes the forme's first, as its base ability too. Its
    /// recorded Speed becomes its new Speed stat, as Showdown's `setSpecies` sets it.
    ///
    /// Its HP stays as it is. Showdown works out the new maximum HP and heals by the
    /// difference, but no forme the engine changes into has different base HP; the
    /// caller checks that.
    pub(crate) fn change_forme(&mut self, species: SpeciesId, patch: &Patch) {
        let data = patch.pokedex[species.data_id()];
        let nature = patch.natures[self.nature.as_str()];
        let stats = stats::stats(&data.base_stats, &self.stat_points, nature);
        debug_assert_eq!(
            stats.hp, self.stats.hp,
            "the caller checks HP doesn't change"
        );
        let ability = AbilityId::new(&ps_data::to_id(&data.abilities.first))
            .expect("a species' abilities exist");
        self.species = species;
        self.types.clone_from(&data.types);
        self.stats = StatsTable {
            hp: self.stats.hp,
            ..stats
        };
        self.recorded_speed = i32::from(stats.spe);
        self.ability = ability;
        self.ability_state = AbilityState::NONE;
        self.base_ability = ability;
    }

    /// Its conditions, which only `conditions/lifecycle.rs` can change.
    pub(crate) const fn volatiles_mut(&mut self) -> &mut Conditions<Volatile> {
        &mut self.volatiles
    }

    /// Who has attacked it, oldest first (`attacked_by.rs`).
    pub(crate) fn attacked_by(&self) -> &[Attacker] {
        &self.attacked_by
    }

    pub(crate) const fn attacked_by_mut(&mut self) -> &mut Vec<Attacker> {
        &mut self.attacked_by
    }

    pub(crate) const fn set_ability(&mut self, ability: AbilityId) {
        self.ability = ability;
        self.ability_state = AbilityState::NONE;
    }

    pub(crate) const fn set_last_move(&mut self, id: MoveId) {
        self.last_move = Some(id);
    }

    /// Says whether its move this turn worked, as Showdown's `moveThisTurnResult`.
    pub(crate) const fn set_move_worked(&mut self, worked: bool) {
        self.move_worked.this_turn = worked;
    }

    /// Counts another turn on the field, and keeps whether its move this turn worked as
    /// last turn's, as Showdown's `endTurn` does.
    pub(crate) const fn end_turn_on_field(&mut self) {
        self.active_turns = self.active_turns.saturating_add(1);
        self.move_worked = MoveWorked {
            this_turn: false,
            last_turn: self.move_worked.this_turn,
        };
    }

    /// Loses what lasts only while it's on the field, as it leaves: Showdown's
    /// `clearVolatile`. Its ability goes back to the one it normally has, and its
    /// recorded Speed to its Speed stat, as Showdown's `setSpecies` sets it.
    pub(crate) fn leave_field(&mut self) {
        self.boosts = Boosts::default();
        self.volatiles = Conditions::new();
        self.ability = self.base_ability;
        self.ability_state = AbilityState::NONE;
        self.last_move = None;
        self.move_worked = MoveWorked::default();
        self.recorded_speed = i32::from(self.stats.spe);
        self.attacked_by.clear();
    }

    /// Starts counting its turns on the field again, and forgets which moves it used
    /// there, as it comes in.
    pub(crate) fn enter_field(&mut self) {
        self.active_turns = 0;
        for slot in &mut self.moves {
            slot.used = false;
        }
    }

    pub(crate) const fn set_recorded_speed(&mut self, speed: i32) {
        self.recorded_speed = speed;
    }

    pub(crate) const fn set_hp(&mut self, hp: u16) {
        self.hp = hp;
    }

    /// Its status, which only `conditions/status_operations.rs` can change.
    pub(crate) const fn status_mut(&mut self) -> &mut Option<Status> {
        &mut self.status
    }

    pub(crate) const fn boosts_mut(&mut self) -> &mut Boosts {
        &mut self.boosts
    }

    pub(crate) fn moves_mut(&mut self) -> &mut [MoveSlot] {
        &mut self.moves
    }

    /// Takes its item away because it was used up.
    pub(crate) const fn use_up_item(&mut self) {
        self.last_item = self.item;
        self.item = None;
    }

    /// Takes its item away without making it the last it used, as when an Air Balloon
    /// pops or Symbiosis gives it away.
    pub(crate) const fn lose_item(&mut self) {
        self.item = None;
    }

    /// Gives it an item.
    pub(crate) const fn set_item(&mut self, item: ItemId) {
        self.item = Some(item);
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
