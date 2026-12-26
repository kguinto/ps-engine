//! What a Pokémon keeps while it has transformed (`transform.rs`): Showdown's
//! `transformed` and `baseMoveSlots`.
//!
//! Transforming gives it copies of its target's moves in place of its own, which it
//! keeps aside to take back as it leaves the field (`Pokemon::leave_field`). Whether it
//! has them aside is whether it has transformed, so a Pokémon that never has is saved as
//! before. The rest of what it copies is kept where it always is: its species and types
//! as a forme that lasts while it's on the field (`pokemon/forme.rs`), its stats as its
//! stats in battle, its stages, conditions and ability.

use super::{MoveSlot, Pokemon};

impl Pokemon {
    /// Whether it has transformed since it came in: Showdown's `transformed`, which
    /// Transform checks, and which stops the abilities that change their holder's forme.
    #[must_use]
    pub const fn transformed(&self) -> bool {
        self.base_moves.is_some()
    }

    /// Marks it transformed, with `moves` in place of its own, which it keeps aside.
    pub(crate) fn transform_moves(&mut self, moves: Vec<MoveSlot>) {
        let own = std::mem::replace(&mut self.moves, moves);
        self.base_moves.get_or_insert(own);
    }
}
