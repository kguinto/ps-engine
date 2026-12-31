//! One of a Pokémon's moves, with its PP and whether it can be chosen: Showdown's
//! `moveSlot`.
//!
//! A Pokémon has the moves it was entered with, worked out when the battle is set up
//! (`pokemon.rs`), until it transforms, which gives it copies of its target's with
//! at most 5 PP each (`transform.rs`); leaving the field gives its own back.

use serde::{Deserialize, Serialize};

use crate::MoveId;

/// One of a Pokémon's moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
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
