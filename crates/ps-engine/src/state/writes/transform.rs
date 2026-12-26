//! The write a Pokémon makes as it transforms (`transform.rs`): its species and types
//! become its target's, as a forme that lasts while it's on the field, and its moves
//! copies of its target's, with its own kept aside (`pokemon/transformed.rs`).
//!
//! Unlike a change of forme (`writes/pokemon.rs`), it keeps the stats its own forme gives
//! and its base ability: Showdown's `setSpecies` with `isTransform` leaves its
//! `baseStoredStats`, which its player's request shows. The stats it copies are its
//! stats in battle, written apart. Its recorded Speed is the one `setSpecies` works out,
//! from the target's species with its own nature and Stat Points, before the copied stats
//! replace them.

use ps_data::Patch;

use crate::battle::Battle;
use crate::{Change, FormeLasts, MoveSlot, PokemonId, SpeciesId, TypeName};

impl Battle<'_> {
    /// Gives a Pokémon another's species, forme types and moves, as it transforms.
    pub(crate) fn write_transformed(
        &mut self,
        pokemon: PokemonId,
        species: SpeciesId,
        types: Vec<TypeName>,
        moves: Vec<MoveSlot>,
        patch: &Patch,
    ) {
        let holder = self.state.pokemon(pokemon);
        let stats = *holder.base_stored_stats();
        let base_ability = holder.base_ability();
        let speed = holder.forme_stats(species, patch).spe;
        let shown = self.tracing().then(|| self.pokemon_ref(pokemon));
        let holder = self.state.pokemon_mut(pokemon);
        holder.set_forme(
            species,
            &types,
            stats,
            base_ability,
            FormeLasts::WhileOnField,
        );
        holder.transform_moves(moves.clone());
        if let Some(shown) = shown {
            self.trace_change(|_| Change::Forme {
                pokemon: shown,
                species,
                types,
                stats,
                base_ability,
                lasts: FormeLasts::WhileOnField,
            });
            self.trace_change(|_| Change::Transformed {
                pokemon: shown,
                moves,
            });
        }
        self.write_recorded_speed(pokemon, i32::from(speed));
    }
}
