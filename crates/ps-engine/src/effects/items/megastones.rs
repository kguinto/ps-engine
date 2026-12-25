//! The Mega Stones: their only code is Showdown's `onTakeItem`, which stops one being
//! taken from, or given to, a Pokémon that could Mega Evolve with it (`held_items.rs`).
//! Mega Evolving itself is the battle's, not the stone's. They work the same way, so
//! they share this file, which lists those ported.

use crate::effects::Hooks;

/// The Mega Stones ported. One left out stops a battle as it comes in (`effects.rs`).
const STONES: [&str; 3] = ["abomasite", "aggronite", "kangaskhanite"];

/// What a Mega Stone does, or `None` if it isn't one of these.
pub(super) fn hooks(id: &str) -> Option<Hooks> {
    STONES.contains(&id).then_some(HOOKS)
}

const HOOKS: Hooks = Hooks {
    // Showdown: `!item.megaStone?.[pokemon.baseSpecies.baseSpecies]`, for the Pokémon it
    // would be taken from, or given to.
    take_item: Some(|battle, item, pokemon, _| Ok(!battle.mega_stone_of(item, pokemon))),
    ..Hooks::NONE
};

#[cfg(test)]
mod tests {
    use super::STONES;

    #[test]
    fn each_is_a_mega_stone() {
        for id in STONES {
            let item = crate::ItemId::new(id).unwrap_or_else(|| panic!("{id} isn't an item"));
            let data = &ps_data::data().items[item.as_str()];
            assert!(data[0].data.mega_stone.is_some(), "{id}");
        }
    }
}
