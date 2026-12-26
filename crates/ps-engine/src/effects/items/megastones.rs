//! The Mega Stones: every item the game data marks as one (`megaStone` in Showdown,
//! `mega_stone` in ps-data), with no list. Their only code is Showdown's `onTakeItem`,
//! which stops one being taken from, or given to, a Pokémon that could Mega Evolve with
//! it, or has (`held_items.rs`). Mega Evolving itself is the battle's, not the stone's.
//!
//! Showdown words that check two ways. Most stones ask whether the Pokémon's base
//! species, such as `Charizard` for every Charizard forme, is one the stone is for.
//! Floettite, Meowsticite and Tatsugirinite (and Magearnite, which Champions doesn't
//! have) ask instead whether the Pokémon's own forme is one the stone is for, or one it
//! Mega Evolves into, because Floettite is for `Floette-Eternal` alone. This rule asks
//! all three questions at once (is the base species, the forme, or the Mega forme the
//! stone's), which gives the same answer as Showdown's own check for every stone in the
//! data: the test below checks why, so a new stone that breaks it fails there. A third
//! wording, Zygardite's, isn't in Champions.
//!
//! Both read Showdown's `baseSpecies`: the forme the Pokémon has for the rest of the
//! battle, not one it took on the field, so a Pokémon that has transformed is asked about
//! as itself (`transform.rs`).

use crate::effects::{Battle, Hooks};
use crate::{ItemId, PokemonId};

/// What a Mega Stone does, or `None` if the item isn't one.
pub(super) fn hooks(id: &str) -> Option<Hooks> {
    ps_data::data()
        .items
        .get(id)
        .is_some_and(|versions| versions.iter().any(|v| v.data.mega_stone.is_some()))
        .then_some(HOOKS)
}

const HOOKS: Hooks = Hooks {
    take_item: Some(|battle, item, pokemon, _| Ok(!stone_of(battle, item, pokemon))),
    ..Hooks::NONE
};

/// Whether a Mega Stone is one a Pokémon could Mega Evolve with, or has, so that
/// Showdown won't let it be taken from or given to the Pokémon.
fn stone_of(battle: &Battle<'_>, item: ItemId, pokemon: PokemonId) -> bool {
    let species = battle.state.pokemon(pokemon).base_species();
    let species = &battle.patch.pokedex[species.data_id()];
    let base = species.base_species.as_deref().unwrap_or(&species.name);
    battle.patch.items[item.as_str()]
        .mega_stone
        .as_ref()
        .is_some_and(|stones| {
            stones.contains_key(base)
                || stones.contains_key(&species.name)
                || stones.values().any(|mega| *mega == species.name)
        })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::hooks;

    /// The stones whose `onTakeItem` in Showdown asks about the Pokémon's own forme
    /// rather than its base species. Only the test lists them.
    const BY_FORME: [&str; 3] = ["floettite", "meowsticite", "tatsugirinite"];

    /// A forme's base species, by name.
    fn base_of(name: &str) -> String {
        let data = &ps_data::data().pokedex[ps_data::to_id(name).as_str()][0].data;
        data.base_species
            .clone()
            .unwrap_or_else(|| data.name.clone())
    }

    #[test]
    fn takes_every_mega_stone_and_nothing_else() {
        let mut stones = 0;
        for (id, versions) in &ps_data::data().items {
            let is_stone = versions.iter().any(|v| v.data.mega_stone.is_some());
            assert_eq!(hooks(id).is_some(), is_stone, "{id}");
            stones += usize::from(is_stone);
        }
        assert!(stones > 80, "only {stones} Mega Stones");
        assert!(hooks("leftovers").is_none());
        for id in BY_FORME {
            assert!(hooks(id).is_some(), "{id}");
        }
    }

    /// The rule asks three things: whether the base species is a key of the stone, the
    /// forme is a key, or the forme is a value. Where every key's and every value's base
    /// species is a key, that's Showdown's usual check (by base species alone). Where
    /// every forme of a base species that's a key is itself a key or a value, it's
    /// Showdown's check by forme.
    #[test]
    fn each_stone_matches_its_check_in_showdown() {
        let data = ps_data::data();
        let formes_of = |base: &str| -> Vec<String> {
            data.pokedex
                .values()
                .map(|v| &v[0].data)
                .filter(|s| s.base_species.as_deref().unwrap_or(&s.name) == base)
                .map(|s| s.name.clone())
                .collect()
        };
        for (id, versions) in &data.items {
            for version in versions {
                let Some(stones) = &version.data.mega_stone else {
                    continue;
                };
                let stones: &BTreeMap<String, String> = stones;
                if BY_FORME.contains(&id.as_str()) {
                    for base in stones.keys().filter(|key| base_of(key) == **key) {
                        for forme in formes_of(base) {
                            assert!(
                                stones.contains_key(&forme) || stones.values().any(|m| *m == forme),
                                "{id}: {forme} would be held back by its base species alone"
                            );
                        }
                    }
                } else {
                    for name in stones.keys().chain(stones.values()) {
                        assert!(
                            stones.contains_key(&base_of(name)),
                            "{id}: {name} would be held back by its forme alone"
                        );
                    }
                }
            }
        }
    }
}
