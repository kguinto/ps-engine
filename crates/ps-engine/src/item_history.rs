//! What a Pokémon keeps of the items it has held ([`ItemHistory`]): Showdown's
//! `lastItem`, `usedItemThisTurn` and `ateBerry`. One write changes them
//! (`update_item_history`, in `state/writes/pokemon.rs`).
//!
//! Using up or eating an item makes it the last item and marks it used this turn
//! (`held_items.rs`), and eating a berry marks that a berry was eaten, which lasts the
//! rest of the battle. An item taken, given away or popped, as an Air Balloon is, is none
//! of these. Pickup takes the last item of a Pokémon next to it that used one this turn,
//! which forgets it (`effects/abilities/pickup.rs`).
//!
//! The mark for this turn goes as each turn after the first starts (`next_turn.rs`) and
//! as the Pokémon leaves the field, as Showdown's `endTurn` and `switchIn` clear it. The
//! last item and the berry eaten stay when it leaves, as in Showdown since Generation 5.

use serde::{Deserialize, Serialize};

use crate::ItemId;

/// What a Pokémon keeps of the items it has held.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ItemHistory {
    /// The last item it used up or ate, until something takes it back: Showdown's
    /// `lastItem`.
    pub last: Option<ItemId>,
    /// Whether it used up or ate an item this turn: Showdown's `usedItemThisTurn`.
    pub used_this_turn: bool,
    /// Whether it has eaten a berry in this battle: Showdown's `ateBerry`.
    pub ate_berry: bool,
}
