//! What a battle starts from.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{
    AbilityId, Gender, ItemId, MoveId, NatureId, PatchId, PokemonId, RegulationId, SpeciesId,
    StatsTable,
};

/// Everything that decides how a battle starts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BattleSpec {
    /// The VGC regulation.
    pub regulation: RegulationId,
    /// The game patch, or `None` for the newest one the regulation is played in.
    /// Any date works, and means the patch that was current then. A patch whose
    /// Showdown plays the regulation on a mod of its own, which keeps the regulation's
    /// older behavior, is refused ([`SpecError::OwnMod`]).
    pub patch: Option<PatchId>,
    /// Singles or doubles. Left out, it's doubles.
    #[serde(default)]
    pub game_type: GameType,
    /// Player 1, then player 2.
    pub players: [PlayerSpec; 2],
}

/// How many Pokémon each side has on the field at once. A regulation is played in
/// both, as Showdown's VGC (doubles) and Battle Stadium Singles formats for it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GameType {
    /// One Pokémon on each side.
    Singles,
    /// Two.
    #[default]
    Doubles,
}

impl GameType {
    /// How many Pokémon each side has on the field at once.
    #[must_use]
    pub const fn active_per_side(self) -> usize {
        match self {
            Self::Singles => 1,
            Self::Doubles => 2,
        }
    }

    /// How many Pokémon each player brings from team preview. Showdown's Flat Rules
    /// set it by the game type (`Picked Team Size = Auto`).
    #[must_use]
    pub const fn bring(self) -> u8 {
        match self {
            Self::Singles => 3,
            Self::Doubles => 4,
        }
    }

    /// The name Showdown writes for it in the log's header.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Singles => "singles",
            Self::Doubles => "doubles",
        }
    }
}

/// A player and their team.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerSpec {
    /// Their name, as shown in the log.
    pub name: String,
    /// Their team: at least one Pokémon for each place on the field (1 in singles, 2
    /// in doubles), and at most six.
    pub team: Vec<PokemonSet>,
}

/// One Pokémon on a team. Its level isn't here because Champions battles are
/// always at level 50.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PokemonSet {
    /// Its nickname, or `None` to use the species name. It's cut to 20 UTF-16
    /// units, as in Showdown, so most emoji count as two.
    pub nickname: Option<String>,
    /// Its species and forme.
    pub species: SpeciesId,
    /// Its gender. `None` is only allowed for a species that has just one.
    pub gender: Option<Gender>,
    /// Whether it's shiny.
    pub shiny: bool,
    /// Its ability.
    pub ability: AbilityId,
    /// Its item.
    pub item: Option<ItemId>,
    /// Its nature.
    pub nature: NatureId,
    /// Its Stat Points.
    pub stat_points: StatsTable,
    /// Its moves, from one to four.
    pub moves: Vec<MoveId>,
}

/// Why a battle can't be set up.
///
/// This only covers what the engine needs to run. It doesn't check that a team is
/// legal in the regulation.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SpecError {
    /// The patch is older than the first one.
    PatchTooOld(PatchId),
    /// The regulation isn't played in the patch.
    NotPlayed {
        /// The regulation.
        regulation: RegulationId,
        /// The patch.
        patch: PatchId,
    },
    /// Showdown plays the regulation in the patch on a mod of its own, such as
    /// `championsregma`, which keeps some of the regulation's older behavior. The
    /// engine follows each patch's own code, so it doesn't support this yet.
    OwnMod {
        /// The regulation.
        regulation: RegulationId,
        /// The patch.
        patch: PatchId,
        /// Showdown's mod for the regulation.
        showdown_mod: &'static str,
    },
    /// A team has fewer Pokémon than its side has places on the field, or more than
    /// six. Showdown can't start a battle with an empty place.
    TeamSize {
        /// The player, from 1.
        player: usize,
        /// How many it has.
        size: usize,
        /// The fewest it can have: one for each place on the field.
        min: usize,
    },
    /// Something is wrong with one Pokémon.
    Pokemon {
        /// Which one.
        id: PokemonId,
        /// What's wrong.
        problem: SpecProblem,
    },
}

/// What's wrong with a Pokémon in a [`BattleSpec`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SpecProblem {
    /// The species isn't in the patch.
    Species(SpeciesId),
    /// The ability isn't in the patch.
    Ability(AbilityId),
    /// The item isn't in the patch.
    Item(ItemId),
    /// The nature isn't in the patch.
    Nature(NatureId),
    /// The move isn't in the patch.
    Move(MoveId),
    /// It has no moves, or more than four.
    MoveCount(usize),
    /// It has no gender, and its species could be either.
    MissingGender,
}

impl fmt::Display for SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PatchTooOld(patch) => write!(f, "{patch} is before the first patch"),
            Self::NotPlayed { regulation, patch } => {
                write!(f, "regulation {regulation} isn't played in patch {patch}")
            }
            Self::OwnMod {
                regulation,
                patch,
                showdown_mod,
            } => write!(
                f,
                "regulation {regulation} in patch {patch} runs on Showdown's mod \
                 {showdown_mod}, which the engine doesn't support"
            ),
            Self::TeamSize { player, size, min } => {
                write!(
                    f,
                    "player {player} has {size} Pokémon; a team has {min} to 6"
                )
            }
            Self::Pokemon { id, problem } => {
                write!(f, "{}'s Pokémon {}: {problem}", id.side, id.index + 1)
            }
        }
    }
}

impl fmt::Display for SpecProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Species(id) => write!(f, "species {id} isn't in this patch"),
            Self::Ability(id) => write!(f, "ability {id} isn't in this patch"),
            Self::Item(id) => write!(f, "item {id} isn't in this patch"),
            Self::Nature(id) => write!(f, "nature {id} isn't in this patch"),
            Self::Move(id) => write!(f, "move {id} isn't in this patch"),
            Self::MoveCount(count) => write!(f, "it has {count} moves; it needs 1 to 4"),
            Self::MissingGender => f.write_str("it needs a gender"),
        }
    }
}

impl std::error::Error for SpecError {}
