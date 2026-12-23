//! Where things are: sides, slots on the field, and Pokémon.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// A player's side.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SideId {
    /// Player 1.
    P1,
    /// Player 2.
    P2,
}

impl SideId {
    /// Both sides, player 1 first.
    pub const ALL: [Self; 2] = [Self::P1, Self::P2];

    /// 0 for player 1, 1 for player 2.
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// The other side.
    #[must_use]
    pub const fn foe(self) -> Self {
        match self {
            Self::P1 => Self::P2,
            Self::P2 => Self::P1,
        }
    }
}

impl fmt::Display for SideId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::P1 => "p1",
            Self::P2 => "p2",
        })
    }
}

/// One of a side's two places on the field.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Slot {
    /// The first slot: the player's own left.
    A,
    /// The second slot.
    B,
}

impl Slot {
    /// 0 for the first slot, 1 for the second.
    pub(crate) const fn index(self) -> usize {
        self as usize
    }
}

/// A place on the field, written `p1a`. It isn't tied to a Pokémon: it means
/// whoever is there at the time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Position {
    /// Whose place it is.
    pub side: SideId,
    /// Which of the side's places.
    pub slot: Slot,
}

impl Position {
    /// Player 1's first slot.
    pub const P1A: Self = Self::new(SideId::P1, Slot::A);
    /// Player 1's second slot.
    pub const P1B: Self = Self::new(SideId::P1, Slot::B);
    /// Player 2's first slot.
    pub const P2A: Self = Self::new(SideId::P2, Slot::A);
    /// Player 2's second slot.
    pub const P2B: Self = Self::new(SideId::P2, Slot::B);

    /// A place on the field.
    #[must_use]
    pub const fn new(side: SideId, slot: Slot) -> Self {
        Self { side, slot }
    }
}

impl fmt::Display for Position {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let slot = match self.slot {
            Slot::A => 'a',
            Slot::B => 'b',
        };
        write!(f, "{}{slot}", self.side)
    }
}

/// Text that isn't a position such as `p1a`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsePositionError(String);

impl fmt::Display for ParsePositionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "not a position such as p1a: {:?}", self.0)
    }
}

impl std::error::Error for ParsePositionError {}

impl FromStr for Position {
    type Err = ParsePositionError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "p1a" => Ok(Self::P1A),
            "p1b" => Ok(Self::P1B),
            "p2a" => Ok(Self::P2A),
            "p2b" => Ok(Self::P2B),
            _ => Err(ParsePositionError(s.to_owned())),
        }
    }
}

impl TryFrom<String> for Position {
    type Error = ParsePositionError;

    fn try_from(s: String) -> Result<Self, Self::Error> {
        s.parse()
    }
}

impl From<Position> for String {
    fn from(position: Position) -> Self {
        position.to_string()
    }
}

/// A particular Pokémon, by its place in the team its player entered with. It
/// stays the same for the whole battle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PokemonId {
    /// Whose Pokémon it is.
    pub side: SideId,
    /// Its place in the team, from 0.
    pub index: u8,
}
