//! Leek: raises the critical-hit stage of a Farfetch’d's or a Sirfetch’d's moves by two
//! (`damage/crit.rs`).
//!
//! Showdown asks about the base species of the holder's base species, so Galarian
//! Farfetch’d gets it too, and nothing else does. As with Light Ball (`lightball.rs`),
//! the engine's base species is Showdown's, a forme that lasts the rest of the battle.

use crate::effects::Hooks;

pub(super) const HOOKS: Hooks = Hooks {
    modify_crit_ratio: Some(|battle, holder, _, ratio| {
        let id = battle.state.pokemon(holder).base_species().data_id();
        let species = &battle.patch.pokedex[id];
        let base = species.base_species.as_deref().unwrap_or(&species.name);
        if matches!(ps_data::to_id(base).as_str(), "farfetchd" | "sirfetchd") {
            ratio + 2
        } else {
            ratio
        }
    }),
    ..Hooks::NONE
};
