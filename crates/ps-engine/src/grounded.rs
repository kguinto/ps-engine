//! Whether a Pokémon is on the ground: Showdown's `isGrounded`, which decides whether
//! Ground moves can hit it and whether terrains affect it.
//!
//! Ingrain keeps a Pokémon on the ground (`moves/ingrain.rs`). Otherwise Flying types,
//! Levitate and Magnet Rise (`moves/magnetrise.rs`), in that order, keep it off the
//! ground. Showdown also checks Gravity (before Ingrain), Smack Down, Iron Ball,
//! Telekinesis, Air Balloon and Eelevate. None of those is ported, so a battle stops
//! before any can be in play.

use crate::battle::Battle;
use crate::moves::{ingrain, magnetrise};
use crate::{AbilityId, PokemonId, TypeName};

/// How a Pokémon is kept off the ground, if it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Grounded {
    /// It's on the ground.
    Yes,
    /// It's a Flying type.
    Flying,
    /// Its ability is Levitate, which Showdown names when it makes a move miss.
    Levitate,
    /// It's floating by Magnet Rise.
    MagnetRise,
}

impl Battle<'_> {
    /// Whether a Pokémon is on the ground, and if not, why.
    pub(crate) fn grounded(&self, id: PokemonId) -> Grounded {
        let pokemon = self.state.pokemon(id);
        if ingrain::has(self, id) {
            Grounded::Yes
        } else if pokemon.types().contains(&TypeName::Flying) {
            Grounded::Flying
        } else if pokemon.ability() == AbilityId::new("levitate").expect("an ability") {
            Grounded::Levitate
        } else if magnetrise::has(self, id) {
            Grounded::MagnetRise
        } else {
            Grounded::Yes
        }
    }
}
