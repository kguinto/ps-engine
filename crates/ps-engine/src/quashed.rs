//! A move action sent to the back of the turn's queue by Quash, which Showdown does by
//! giving it the `order` of 201, behind the 200 of every other move.
//!
//! Quash marks the action ([`MoveAction::quashed`]) and leaves it where it is. The queue
//! isn't sorted again until the action using Quash is over; then `turn.rs` sorts the
//! moves still to come by their order first, so a marked action goes after every other
//! move, even one moved up (`prioritized.rs`), since Showdown's 201 replaces its 3. Two
//! marked actions go by priority and Speed between themselves, and tie as any other
//! moves do. The mark is part of the saved queue when a turn stops partway, as for
//! Emergency Exit (`state.rs`).
//!
//! [`MoveAction::quashed`]: crate::use_move::MoveAction::quashed

use crate::PokemonId;
use crate::battle::Battle;

impl Battle<'_> {
    /// Sends a Pokémon's first move action still to come to the back of the queue, as
    /// [`Battle::queued_move`] finds it. Gives whether it had one.
    pub(crate) fn send_to_back(&mut self, pokemon: PokemonId) -> bool {
        let Some(place) = self.queued_move(pokemon) else {
            return false;
        };
        self.queue[place].0.quashed = true;
        true
    }
}
