//! Random results: what they're called, and how the caller decides them.
//!
//! Every random result in a battle is a *roll* with a [`RollId`] (see `roll_name.rs`
//! for how names are written). The caller can
//! set any roll by name, and says where the rest come from with [`Rest`]. The
//! engine never makes up a result of its own.
//!
//! # Ties
//!
//! Ties between effects or moves are settled by a roll too. From raw numbers
//! ([`Rest::List`]) they're shuffled fairly, with Showdown's Fisher–Yates, but from
//! the engine's own starting order, so the result won't match Showdown's order for
//! the same numbers. The engine rolls only the ties that can change something, while
//! Showdown spends numbers on ties that can't, so a Showdown seed can't be replayed
//! here anyway. The parity checker sets ties by name instead. Two ways to use them:
//!
//! - **A game server** passes its own numbers as [`Rest::List`], reads
//!   [`StepOutput::rolls`](crate::StepOutput::rolls) for the named ties that were
//!   decided, and replays a turn by passing each record's `value` back by name.
//! - **A deterministic searcher** plays with [`Rolls::likeliest`], reads each tie's
//!   name and `options`, and replays from the same state with `chosen` set by name,
//!   one branch per order. It can do this iteratively, because names don't shift
//!   between branches: moments are counted whether or not they tie.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{BoostStat, EffectName, MoveId, Position, RollId, StatusId, TypeName};

/// Where a step's random results come from.
#[derive(Clone, Copy, Debug)]
pub struct Rolls<'a> {
    /// Results set by name. One that doesn't come up, or whose value doesn't fit, is
    /// reported in [`StepOutput::unused`](crate::StepOutput::unused).
    pub chosen: &'a BTreeMap<RollId, RollValue>,
    /// Where every other result comes from.
    pub rest: Rest<'a>,
}

/// Where the results that weren't set by name come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rest<'a> {
    /// Always the most likely result.
    Likeliest,
    /// These numbers, in order, each turned into a result as Showdown would.
    ///
    /// Ties are shuffled from the engine's own starting order, so their order won't
    /// match Showdown's for the same numbers. See the module docs, "Ties".
    List(&'a [u32]),
}

static NOTHING_CHOSEN: BTreeMap<RollId, RollValue> = BTreeMap::new();

impl<'a> Rolls<'a> {
    /// Nothing chosen; everything is the most likely result.
    #[must_use]
    pub const fn likeliest() -> Self {
        Self::from_rest(Rest::Likeliest)
    }

    /// Nothing chosen; everything comes from a list of numbers.
    #[must_use]
    pub const fn list(numbers: &'a [u32]) -> Self {
        Self::from_rest(Rest::List(numbers))
    }

    const fn from_rest(rest: Rest<'a>) -> Self {
        Self {
            chosen: &NOTHING_CHOSEN,
            rest,
        }
    }
}

/// The result of a roll.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum RollValue {
    /// Whether something happens.
    Happens(bool),
    /// A damage roll, as a percentage from 85 to 100.
    Damage(u8),
    /// A number, such as how many times a move hits.
    Number(u8),
    /// One of several things.
    Pick(Pick),
    /// Who goes first, second and so on. Positions left out go last.
    Order(Vec<Position>),
    /// Which effects apply first, for [`Question::DamageOrder`](crate::Question::DamageOrder), and for a tie between
    /// effects of one Pokémon.
    EffectOrder(Vec<(Position, EffectName)>),
}

/// One of several things a roll can pick.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Pick {
    /// None of them.
    Nothing,
    /// A position.
    Position(Position),
    /// A Pokémon, by its place in its team from 0.
    TeamMember(u8),
    /// A move.
    Move(MoveId),
    /// A move of whoever is in a position, such as the foe's move that Forewarn names.
    MoveOf {
        /// Whose move it is.
        position: Position,
        /// The move.
        id: MoveId,
    },
    /// A type.
    Type(TypeName),
    /// A stat.
    Stat(BoostStat),
    /// A status condition.
    Status(StatusId),
}

/// A roll that was made.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct RollRecord {
    /// Its name.
    pub id: RollId,
    /// Every result it could have had, and how likely each was.
    pub options: Vec<RollOption>,
    /// The result [`Rest::Likeliest`] gives.
    pub default: RollValue,
    /// The result it had.
    pub value: RollValue,
    /// Whether the caller set it by name.
    pub chosen: bool,
    /// Whether it could change anything. Showdown makes some rolls that can't, such
    /// as the accuracy of a move that always hits, or the order of everyone on the field
    /// for an event that only some of them react to, where no two that react are tied
    /// together. Such a roll still lists every result.
    pub matters: bool,
    /// Numbers that give this result when supplied through [`Rest::List`].
    pub numbers: Vec<u32>,
}

/// A possible result of a roll.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct RollOption {
    /// The result.
    pub value: RollValue,
    /// How likely it is.
    pub odds: Odds,
}

/// An exact chance: `numerator` in `denominator`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Odds {
    /// How many chances.
    pub numerator: u32,
    /// Out of how many.
    pub denominator: u32,
}
