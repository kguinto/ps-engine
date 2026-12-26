//! A Pokémon's move still to come this turn, as Showdown's queue finds it with
//! `willMove`: the first move action of that Pokémon in the queue's order, unless it has
//! fainted. Sucker Punch and Upper Hand read the move from it, and After You and Quash
//! move the action (`prioritized.rs`, `quashed.rs`).
//!
//! The battle holds the actions still to come while a move is used ([`Battle::queue`],
//! set by `turn.rs`), in the order Showdown's queue has them, with any moved up first. A
//! Pokémon that has switched in this turn has no action there, since a switch isn't a
//! move action, nor does one that has already moved.

use crate::PokemonId;
use crate::battle::Battle;
use crate::use_move::Chosen;

impl Battle<'_> {
    /// Where a Pokémon's first move action still to come is in the queue, or `None` if it
    /// has none or has fainted.
    pub(crate) fn queued_move(&self, pokemon: PokemonId) -> Option<usize> {
        if !self.will_move(pokemon) {
            return None;
        }
        self.queue
            .iter()
            .position(|(action, _)| action.user == pokemon)
    }

    /// What a Pokémon's first move action still to come is for, a move or a recharge, as
    /// [`Battle::queued_move`] finds it.
    pub(crate) fn queued_choice(&self, pokemon: PokemonId) -> Option<Chosen> {
        self.queued_move(pokemon)
            .map(|place| self.queue[place].0.id)
    }
}
