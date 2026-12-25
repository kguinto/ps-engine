//! Hunger Switch: Morpeko changes between its Full Belly Mode and its Hangry Mode at the
//! end of each turn, which changes Aura Wheel's type (`moves/aurawheel.rs`).
//!
//! Showdown's `onResidual`, at order 29 and an ability's default sub-order, 7, changes
//! the forme with `formeChange` (`forme_change.rs`) for as long as Morpeko is on the
//! field, with no source, so `-formechange` has no `[from]`. Only a Pokémon whose
//! species is a Morpeko changes. Showdown also skips a Terastallized one, which can't
//! happen in Champions.

use crate::effects::{Hooks, Residual};
use crate::{FormeLasts, SpeciesId, forme_change};

pub(super) const HOOKS: Hooks = Hooks {
    residual: Some(Residual {
        order: 29,
        sub_order: 7,
        run: |battle, holder| {
            let species = battle.patch.pokedex[battle.state.pokemon(holder).species().data_id()];
            if species.base_species.as_deref().unwrap_or(&species.name) != "Morpeko" {
                return Ok(());
            }
            let forme = if species.name == "Morpeko" {
                "morpekohangry"
            } else {
                "morpeko"
            };
            let forme = SpeciesId::new(forme).expect("Morpeko's formes exist");
            forme_change::change_forme(battle, holder, forme, None, FormeLasts::WhileOnField)
        },
    }),
    ..Hooks::NONE
};
