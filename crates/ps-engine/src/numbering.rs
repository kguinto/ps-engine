//! Numbering the states of a Pokémon's ability, item, status and volatile conditions, as
//! Showdown numbers them (`initEffectState`), with the battle's one count
//! ([`StartOrder`]).
//!
//! Showdown makes a new state, and so may hand out a number, whenever one of these
//! starts. It numbers the state only if it has an id and the Pokémon is on the field
//! (`isActive`, which a fainted Pokémon still is until it's replaced):
//!
//! - as a Pokémon comes in, its ability's state, then its item's, which has no id and so
//!   no number if it holds nothing (`switchIn`);
//! - a new ability, from Mega Evolution or Trace (`setAbility`);
//! - an item given to a Pokémon, as Symbiosis gives one (`setItem`);
//! - a status (`setStatus`), once nothing has stopped it;
//! - a volatile condition (`addVolatile`), once nothing has stopped it, unless the
//!   Pokémon has it already (`conditions/lifecycle.rs`). The number is taken before the
//!   condition starts, and isn't given back if starting fails.
//!
//! Using up an item, or having it taken, empties its state, which sets its number back
//! to 0 (`clearEffectState`), and so does curing a status, which makes its state again
//! with no id (`setStatus('')`). Leaving the field or fainting changes none of these
//! numbers.
//!
//! Conditions on the field, a side, a slot or a Pokémon are numbered as they start
//! (`conditions/lifecycle.rs`). Showdown uses the numbers to break some ties, such as
//! between entry hazards; nothing the engine plays reads them yet.

use crate::PokemonId;
use crate::battle::Battle;
use crate::conditions::StartOrder;

impl Battle<'_> {
    /// Numbers the states of a Pokémon's ability and item as it comes onto the field.
    pub(crate) fn number_coming_in(&mut self, id: PokemonId) {
        let ability = self.state.take_start_order(true);
        let has_item = self.state.pokemon(id).item().is_some();
        let item = self.state.take_start_order(has_item);
        let pokemon = self.state.pokemon_mut(id);
        pokemon.set_ability_order(ability);
        pokemon.set_item_order(item);
    }

    /// Numbers the state of a Pokémon's new ability.
    pub(crate) fn number_ability(&mut self, id: PokemonId) {
        let on_field = self.state.position(id).is_some();
        let order = self.state.take_start_order(on_field);
        self.state.pokemon_mut(id).set_ability_order(order);
    }

    /// Numbers the state of an item given to a Pokémon.
    pub(crate) fn number_item(&mut self, id: PokemonId) {
        let on_field = self.state.position(id).is_some();
        let order = self.state.take_start_order(on_field);
        self.state.pokemon_mut(id).set_item_order(order);
    }

    /// Numbers the state of a Pokémon's new status.
    pub(crate) fn number_status(&mut self, id: PokemonId) {
        let on_field = self.state.position(id).is_some();
        let order = self.state.take_start_order(on_field);
        self.state.pokemon_mut(id).set_status_order(order);
    }

    /// Empties the state of a Pokémon's item as it's used up or taken.
    pub(crate) fn forget_item_order(&mut self, id: PokemonId) {
        self.state.pokemon_mut(id).set_item_order(StartOrder::NONE);
    }
}
