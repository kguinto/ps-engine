//! What each player is being asked to choose, and what they can see of their own
//! side when choosing.

use serde::{Deserialize, Serialize};

use crate::{
    AbilityId, Gender, ItemId, MoveId, MoveTarget, SideId, SpeciesId, StatsTable, StatusId,
};

/// A request for each side.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Requests {
    /// Player 1's.
    pub p1: Request,
    /// Player 2's.
    pub p2: Request,
}

impl Requests {
    /// One side's request.
    #[must_use]
    pub const fn side(&self, side: SideId) -> &Request {
        match side {
            SideId::P1 => &self.p1,
            SideId::P2 => &self.p2,
        }
    }
}

/// What one player is being asked to choose.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Request {
    /// Choose which Pokémon to bring.
    TeamPreview {
        /// How many to bring.
        bring: u8,
        /// The player's own side.
        side: SideInfo,
    },
    /// Choose what each Pokémon on the field does.
    Move {
        /// The options for each slot.
        active: Vec<ActiveOptions>,
        /// The player's own side.
        side: SideInfo,
        /// It has changed since it was first given, because a refused choice showed
        /// something it hid. Showdown's `update`.
        updated: bool,
    },
    /// Choose who to switch in.
    Switch {
        /// Whether each slot has to switch.
        slots: Vec<bool>,
        /// The player's own side.
        side: SideInfo,
    },
    /// Nothing to choose: the other player is choosing.
    Wait {
        /// The player's own side.
        side: SideInfo,
    },
}

/// What one Pokémon on the field can do.
///
/// The `maybe_` fields are for things its player would only find out by trying,
/// such as a foe's Shadow Tag before the ability has been revealed. Only the last
/// Pokémon on a side's field has things hidden, as in Showdown; for the others, the
/// request tells the truth.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a separate fact, as in Showdown's requests"
)]
#[non_exhaustive]
pub struct ActiveOptions {
    /// The moves it can pick from. Empty when it's locked.
    pub moves: Vec<MoveOption>,
    /// What it's locked into, if anything. Its only option is then to choose its first
    /// move, with no target, which chooses that.
    pub locked: Option<Locked>,
    /// Whether it can Mega Evolve.
    pub can_mega: bool,
    /// It can't switch out.
    pub trapped: bool,
    /// It might not be able to switch out.
    pub maybe_trapped: bool,
    /// Some of its moves might be disabled.
    pub maybe_disabled: bool,
    /// It might be locked into a move.
    pub maybe_locked: bool,
}

/// What a Pokémon is locked into, which is all it can do this turn: Showdown's
/// `getLockedMove`. While it's locked, it's trapped and can't Mega Evolve. Any lock into a
/// move, such as Outrage's, is a [`Locked::Move`].
///
/// Not `#[non_exhaustive]`, on purpose: whoever writes the request out has to decide what
/// each new kind of lock looks like, and a wildcard would hide that.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Locked {
    /// Recharging, after a move such as Hyper Beam. Recharge isn't a move, and has no PP.
    Recharge,
    /// Striking with a move it charged last turn, such as Bounce, aimed where it was
    /// aimed then. It takes no PP.
    Move(MoveId),
}

/// A move a Pokémon can pick.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct MoveOption {
    /// The move.
    pub id: MoveId,
    /// PP left and its maximum. `None` when PP doesn't apply, as for Struggle.
    pub pp: Option<(u8, u8)>,
    /// What it can target, which decides whether a target has to be chosen.
    pub target: Option<MoveTarget>,
    /// It can't be picked.
    pub disabled: bool,
    /// Its player picked it in this decision and was told it's disabled. Showdown marks
    /// it with an empty `disabledSource`.
    pub refused: bool,
}

/// A side, as its own player sees it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct SideInfo {
    /// Which side.
    pub id: SideId,
    /// The player's name.
    pub name: String,
    /// Its Pokémon, with those on the field first. Choices to switch refer to this
    /// order.
    pub pokemon: Vec<PokemonInfo>,
}

/// A Pokémon, as its own player sees it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a separate fact, as in Showdown's requests"
)]
#[non_exhaustive]
pub struct PokemonInfo {
    /// Its name.
    pub name: String,
    /// Its species and forme, as its details show it: the forme it has for the rest of
    /// the battle, not one that lasts only while it's on the field, as Showdown's
    /// `details`.
    pub species: SpeciesId,
    /// Its gender.
    pub gender: Gender,
    /// Whether it's shiny.
    pub shiny: bool,
    /// HP left; 0 means it has fainted.
    pub hp: u16,
    /// Maximum HP and its other stats, without changes from battle, in the forme it has
    /// now.
    pub stats: StatsTable,
    /// Its status condition.
    pub status: Option<StatusId>,
    /// Whether it's on the field: one of the first two in the side's lineup. Showdown
    /// says so of the first two at team preview too, before anything is on the field.
    pub active: bool,
    /// Its moves.
    pub moves: Vec<MoveId>,
    /// The ability it normally has.
    pub base_ability: AbilityId,
    /// The ability it has now.
    pub ability: AbilityId,
    /// Its item.
    pub item: Option<ItemId>,
    /// It's inside its partner's mouth, through Commander.
    pub commanding: bool,
    /// It used Revival Blessing this turn and hasn't revived anyone yet: its slot keeps
    /// the move's mark, as Showdown's `reviving` shows, whether or not this request asks
    /// it whom to bring back.
    pub reviving: bool,
}
