//! Whether a Pokémon is on the ground: Showdown's `isGrounded`, which decides whether
//! Ground moves can hit it and whether terrains affect it.
//!
//! Under Gravity everyone is on the ground (`moves/gravity.rs`), and Ingrain, Smack Down
//! (`moves/smackdown.rs`) and an Iron Ball (`effects/items/ironball.rs`) keep a Pokémon
//! on the ground, checked in that order. Otherwise Flying types, Levitate or Eelevate,
//! Magnet Rise (`moves/magnetrise.rs`) and an Air Balloon
//! (`effects/items/airballoon.rs`), in that order, keep it off the ground. An Iron Ball
//! or Air Balloon whose holder ignores its item, as under Klutz or Magic Room, does
//! nothing (`ignored_items.rs`). Showdown also checks Telekinesis, which isn't in
//! Champions.
//!
//! A Flying type that has used Roost isn't one this turn (`moves/roost.rs`), so it's
//! on the ground unless something else holds it up. Showdown also leaves on the ground
//! a Pokémon that is `???` and Flying under Roost, as Burn Up can leave a Fire and
//! Flying type, which comes to the same, as Roost takes its Flying type away too.

use crate::battle::Battle;
use crate::moves::{ingrain, magnetrise, smackdown};
use crate::{AbilityId, PokemonId, TypeName};

/// How a Pokémon is kept off the ground, if it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Grounded {
    /// It's on the ground.
    Yes,
    /// It's a Flying type.
    Flying,
    /// Its ability is Levitate, or Eelevate, which acts the same way. Showdown names it
    /// when it makes a move miss.
    Ability(AbilityId),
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
            || smackdown::has(self, id)
            || self.has_item(id, "ironball")
        {
            Grounded::Yes
        } else if pokemon.types().contains(&TypeName::Flying) {
            Grounded::Flying
        } else if self.has_ability(id, "levitate") || self.has_ability(id, "eelevate") {
            Grounded::Ability(pokemon.ability())
        } else if magnetrise::has(self, id) {
            Grounded::MagnetRise
        } else if self.has_item(id, "airballoon") {
            Grounded::AirBalloon
        } else {
            Grounded::Yes
        }
    }
}
