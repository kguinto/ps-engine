//! A Pokémon's forme and the stats it has in it: Showdown's `species`, `baseSpecies`,
//! `baseStoredStats` and `storedStats`.
//!
//! Its stats are worked out from its forme, nature and Stat Points (`stats.rs`) when the
//! battle is set up and whenever it changes forme (`forme_change.rs`), as Showdown's
//! `setSpecies` works them out: Showdown's `baseStoredStats`, which its player's request
//! shows. A forme that lasts only while it's on the field keeps the one it goes back to as
//! it leaves, with that forme's stats, as Showdown's `clearVolatile` sets its species back
//! to its base species.
//!
//! A few moves change the stats it has in battle without changing its forme, as Speed
//! Swap and Power Split do (`moves/statsplit.rs`): Showdown's `storedStats`, which
//! everything else that reads a stat reads, from damage to the order of actions. The
//! change lasts until its stats are worked out again: as it changes forme, as by Mega
//! Evolving, or as it leaves the field (`Pokemon::leave_field`).

use ps_data::Patch;
use serde::{Deserialize, Serialize};

use super::Pokemon;
use crate::pokemon_types::TypeChange;
use crate::{AbilityId, SpeciesId, StatsTable, TypeName, stats};

/// A forme as a Pokémon has it: its species, the types and the stats it gives.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Forme {
    pub(super) species: SpeciesId,
    pub(super) types: Vec<TypeName>,
    pub(super) stats: StatsTable,
}

/// How long a change of forme lasts: Showdown's `isPermanent`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FormeLasts {
    /// For the rest of the battle, as Mega Evolution does: it becomes the Pokémon's base
    /// forme, which its details show.
    RestOfBattle,
    /// Until the Pokémon leaves the field, as Stance Change's formes do: it then goes back
    /// to its base forme.
    WhileOnField,
}

impl Pokemon {
    /// The forme it has for the rest of the battle, which its details show: Showdown's
    /// base species. It differs from [`species`](Self::species) only while it has a forme
    /// that lasts until it leaves the field.
    #[must_use]
    pub fn base_species(&self) -> SpeciesId {
        self.base_forme
            .as_ref()
            .map_or(self.species, |base| base.species)
    }

    /// The types its forme gives, before any effect changed them: Showdown's `types` as
    /// `setSpecies` sets them, which [`type_change`](Self::type_change) may replace.
    pub(crate) fn forme_types(&self) -> &[TypeName] {
        &self.types
    }

    /// Maximum HP and its other stats as they are in battle: Showdown's `storedStats`,
    /// which every reader of a stat reads. Speed Swap, Power Split and Guard Split change
    /// them while it's on the field; otherwise they're its forme's
    /// ([`base_stored_stats`](Self::base_stored_stats)).
    #[must_use]
    pub fn stats(&self) -> &StatsTable {
        self.stored_stats.as_ref().unwrap_or(&self.stats)
    }

    /// Maximum HP and its other stats in its forme, without changes from battle:
    /// Showdown's `baseStoredStats`, which its player's request shows.
    #[must_use]
    pub const fn base_stored_stats(&self) -> &StatsTable {
        &self.stats
    }

    /// Sets the stats it has in battle, as Speed Swap and the splits do. Its maximum HP
    /// stays.
    pub(crate) fn set_stored_stats(&mut self, to: StatsTable) {
        let to = StatsTable {
            hp: self.stats.hp,
            ..to
        };
        self.stored_stats = (to != self.stats).then_some(to);
    }

    /// The stats it would have in another forme, as Showdown's `setSpecies` works them
    /// out, keeping its HP: Showdown only works out the new maximum HP for a forme that
    /// lasts the rest of the battle, and the caller checks that it doesn't change.
    pub(crate) fn forme_stats(&self, species: SpeciesId, patch: &Patch) -> StatsTable {
        let data = patch.pokedex[species.data_id()];
        let nature = patch.natures[self.nature.as_str()];
        let stats = stats::stats(&data.base_stats, &self.stat_points, nature);
        StatsTable {
            hp: self.stats.hp,
            ..stats
        }
    }

    /// Changes it into another forme: its species, types, stats and base ability. One that
    /// lasts the rest of the battle becomes its base forme; one that lasts while it's on
    /// the field keeps the base forme to go back to. Its stats are the forme's, so any
    /// change Speed Swap or a split made is dropped. Its ability and recorded Speed are
    /// changed apart.
    pub(crate) fn set_forme(
        &mut self,
        species: SpeciesId,
        types: &[TypeName],
        stats: StatsTable,
        base_ability: AbilityId,
        lasts: FormeLasts,
    ) {
        match lasts {
            FormeLasts::RestOfBattle => self.base_forme = None,
            FormeLasts::WhileOnField => {
                if self.base_forme.is_none() {
                    self.base_forme = Some(Forme {
                        species: self.species,
                        types: self.types.clone(),
                        stats: self.stats,
                    });
                }
            }
        }
        self.species = species;
        self.types = types.to_vec();
        self.type_change = TypeChange::default();
        self.stats = stats;
        self.stored_stats = None;
        self.base_ability = base_ability;
    }
}
