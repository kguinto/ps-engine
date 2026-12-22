//! A Pokémon in a battle: what it was entered with, worked out once when the battle is
//! set up, and what changes as the battle goes on.
//!
//! Its stats and PP follow Champions' rules (`stats.rs`). Its name is Showdown's: the
//! nickname or the base species, cut to 20 UTF-16 units.

use ps_data::{Patch, Species};
use serde::{Deserialize, Serialize};

use crate::spec::SpecProblem;
use crate::{
    AbilityId, Boosts, Gender, ItemId, MoveId, PokemonSet, SpeciesId, StatsTable, StatusId,
    TypeName, stats,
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
    item: Option<ItemId>,
    last_item: Option<ItemId>,
    stats: StatsTable,
    hp: u16,
    status: Option<StatusId>,
    boosts: Boosts,
    recorded_speed: i32,
    moves: Vec<MoveSlot>,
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
    /// It has been used since its Pokémon last came in.
    pub used: bool,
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
                    used: false,
                })
            })
            .collect::<Result<_, _>>()?;
        let gender = set
            .gender
            .or(species.gender)
            .ok_or(SpecProblem::MissingGender)?;
        let stats = stats::stats(&species.base_stats, &set.stat_points, nature);
        Ok(Self {
            name: name(set, species),
            species: set.species,
            types: species.types.clone(),
            gender,
            shiny: set.shiny,
            base_ability: set.ability,
            ability: set.ability,
            item: set.item,
            last_item: None,
            hp: stats.hp,
            status: None,
            boosts: Boosts::default(),
            // Showdown starts it at the Speed stat, before anything can change it.
            recorded_speed: i32::from(stats.spe),
            stats,
            moves,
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

    /// The ability it was entered with.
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
        self.status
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
