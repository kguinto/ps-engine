//! The state of a battle: a plain value that can be copied, compared and saved.

use ps_data::{Patch, Species};
use serde::{Deserialize, Serialize};

use crate::spec::{SpecError, SpecProblem};
use crate::{
    AbilityId, BattleSpec, Gender, ItemId, MoveId, PatchId, PlayerSpec, PokemonId, PokemonSet,
    RegulationId, Requests, Seed, SideId, SpeciesId, StatsTable, stats,
};

/// A battle at a point where it's waiting for something, or over.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BattleState {
    regulation: RegulationId,
    patch: PatchId,
    seed: Seed,
    progress: Progress,
    sides: [Side; 2],
}

/// How far the battle has got.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Progress {
    NotStarted,
}

/// What a battle is waiting for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Nothing has happened yet. The first step starts the battle and takes no
    /// choices.
    NotStarted,
    /// The players have to choose something.
    Awaiting(Requests),
    /// It's over.
    Ended(BattleResult),
}

/// How a battle ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BattleResult {
    /// One side won.
    Win(SideId),
    /// Nobody won.
    Tie,
}

impl BattleState {
    /// Sets up a battle without starting it. Nothing random happens here.
    ///
    /// # Errors
    ///
    /// If the spec asks for something the patch doesn't have, or leaves out
    /// something the engine needs. Teams that break the regulation's rules aren't
    /// an error.
    pub fn new(spec: &BattleSpec) -> Result<Self, SpecError> {
        let patch = find_patch(spec)?;
        let [p1, p2] = &spec.players;
        Ok(Self {
            regulation: spec.regulation,
            patch: patch.id,
            seed: spec.seed,
            progress: Progress::NotStarted,
            sides: [
                Side::new(SideId::P1, p1, &patch)?,
                Side::new(SideId::P2, p2, &patch)?,
            ],
        })
    }

    /// What the battle is waiting for.
    #[must_use]
    pub const fn phase(&self) -> Phase {
        match self.progress {
            Progress::NotStarted => Phase::NotStarted,
        }
    }

    /// The regulation it's played under.
    #[must_use]
    pub const fn regulation(&self) -> RegulationId {
        self.regulation
    }

    /// The game patch it's played in.
    #[must_use]
    pub const fn patch(&self) -> PatchId {
        self.patch
    }

    /// One side of the battle.
    #[must_use]
    pub const fn side(&self, side: SideId) -> &Side {
        match side {
            SideId::P1 => &self.sides[0],
            SideId::P2 => &self.sides[1],
        }
    }
}

/// The patch a battle is played in, by the id of the patch itself rather than any
/// later date the spec gave.
fn find_patch(spec: &BattleSpec) -> Result<Patch, SpecError> {
    let data = ps_data::data();
    let played = &data.regulations[spec.regulation.as_str()].patches;
    let not_played = |patch| SpecError::NotPlayed {
        regulation: spec.regulation,
        patch,
    };
    let newest = |accept: &dyn Fn(PatchId) -> bool| {
        data.patches
            .iter()
            .rev()
            .map(|p| p.id)
            .find(|id| accept(*id))
    };
    let id = match spec.patch {
        Some(asked) => {
            let id = newest(&|id| id <= asked).ok_or(SpecError::PatchTooOld(asked))?;
            if !played.contains(id) {
                return Err(not_played(id));
            }
            id
        }
        None => newest(&|id| played.contains(id)).expect("every regulation is played in a patch"),
    };
    Ok(ps_data::patch(id).expect("the id comes from the list of patches"))
}

/// One side of a battle.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Side {
    name: String,
    pokemon: Vec<Pokemon>,
}

impl Side {
    fn new(side: SideId, player: &PlayerSpec, patch: &Patch) -> Result<Self, SpecError> {
        let count = player.team.len();
        if !(1..=6).contains(&count) {
            return Err(SpecError::TeamSize {
                player: side.index() + 1,
                size: count,
            });
        }
        let pokemon = (0..)
            .zip(&player.team)
            .map(|(index, set)| {
                Pokemon::new(set, patch).map_err(|problem| SpecError::Pokemon {
                    id: PokemonId { side, index },
                    problem,
                })
            })
            .collect::<Result<_, _>>()?;
        Ok(Self {
            name: player.name.clone(),
            pokemon,
        })
    }

    /// The player's name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The side's Pokémon, in the order of the team it entered with.
    #[must_use]
    pub fn pokemon(&self) -> &[Pokemon] {
        &self.pokemon
    }
}

/// A Pokémon in a battle.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pokemon {
    name: String,
    species: SpeciesId,
    gender: Gender,
    shiny: bool,
    ability: AbilityId,
    item: Option<ItemId>,
    stats: StatsTable,
    hp: u16,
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
}

impl Pokemon {
    fn new(set: &PokemonSet, patch: &Patch) -> Result<Self, SpecProblem> {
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
            gender,
            shiny: set.shiny,
            ability: set.ability,
            item: set.item,
            hp: stats.hp,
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

    /// Its ability.
    #[must_use]
    pub const fn ability(&self) -> AbilityId {
        self.ability
    }

    /// Its item.
    #[must_use]
    pub const fn item(&self) -> Option<ItemId> {
        self.item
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

    /// Its moves.
    #[must_use]
    pub fn moves(&self) -> &[MoveSlot] {
        &self.moves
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
