//! Whether a Pokémon is on the ground: Showdown's `isGrounded`, which decides whether
//! Ground moves can hit it and whether terrains affect it.
//!
//! Under Gravity everyone is on the ground (`moves/gravity.rs`), and Ingrain and an Iron
//! Ball (`effects/items/ironball.rs`) keep a Pokémon on the ground, checked in that
//! order. Otherwise Flying types, Levitate, Magnet Rise (`moves/magnetrise.rs`) and an
//! Air Balloon (`effects/items/airballoon.rs`), in that order, keep it off the ground.
//! Showdown also checks Smack Down, Telekinesis and Eelevate, and ignores the Iron Ball
//! or Air Balloon of a Pokémon whose item does nothing, as under Klutz, Embargo or Magic
//! Room. None of those is ported, so a battle stops before any can be in play.

use crate::battle::Battle;
use crate::moves::{ingrain, magnetrise};
use crate::{ItemId, PokemonId, TypeName};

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
    /// It holds an Air Balloon.
    AirBalloon,
}

impl Battle<'_> {
    /// Whether a Pokémon is on the ground, and if not, why.
    pub(crate) fn grounded(&self, id: PokemonId) -> Grounded {
        let pokemon = self.state.pokemon(id);
        // Showdown's `isGrounded` checks for Gravity and Ingrain directly, not through an
        // event.
        if crate::moves::gravity::on(self)
            || ingrain::has(self, id)
            || pokemon.item() == ItemId::new("ironball")
        {
            Grounded::Yes
        } else if pokemon.types().contains(&TypeName::Flying) {
            Grounded::Flying
        } else if self.has_ability(id, "levitate") {
            Grounded::Levitate
        } else if magnetrise::has(self, id) {
            Grounded::MagnetRise
        } else if pokemon.item() == ItemId::new("airballoon") {
            Grounded::AirBalloon
        } else {
            Grounded::Yes
        }
    }
}
