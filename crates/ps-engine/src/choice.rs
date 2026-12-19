//! What the players choose.

use serde::{Deserialize, Serialize};

use crate::{Position, SideId};

/// The choices for one step: one for each side that has been asked for one.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choices {
    /// Player 1's choice, or `None` if they have nothing to choose.
    pub p1: Option<SideChoice>,
    /// Player 2's choice, or `None` if they have nothing to choose.
    pub p2: Option<SideChoice>,
}

impl Choices {
    /// No choices, which is what the first step takes.
    #[must_use]
    pub const fn none() -> Self {
        Self { p1: None, p2: None }
    }

    /// One side's choice.
    #[must_use]
    pub const fn side(&self, side: SideId) -> Option<&SideChoice> {
        match side {
            SideId::P1 => self.p1.as_ref(),
            SideId::P2 => self.p2.as_ref(),
        }
    }

    /// Whether neither side has chosen anything.
    #[must_use]
    pub const fn is_none(&self) -> bool {
        self.p1.is_none() && self.p2.is_none()
    }
}

/// One side's whole choice.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SideChoice {
    /// What each slot does, the first slot first.
    Slots(Vec<SlotChoice>),
    /// At team preview: which Pokémon to bring, leads first, by their place in the
    /// team from 0.
    Team(Vec<u8>),
}

/// What one slot does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SlotChoice {
    /// Use a move.
    Move {
        /// The move's place in the request's list, from 0.
        index: u8,
        /// The target, for moves that need one chosen.
        target: Option<Position>,
        /// Whether to Mega Evolve first.
        mega: bool,
    },
    /// Switch to another Pokémon, by its place in the request's list, from 0.
    Switch(u8),
    /// Do nothing, for a slot that can't act.
    Pass,
    /// Showdown's automatic choice.
    Default,
}
