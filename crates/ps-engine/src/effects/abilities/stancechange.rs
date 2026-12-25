//! Stance Change: Aegislash takes its Blade Forme before it uses an attack, and its Shield
//! Forme before King's Shield, until it leaves the field.
//!
//! Showdown's `onModifyMove`, at priority 1, which the event runner runs just before the
//! move's line (`modify_move.rs`), changes the forme if it isn't already the one wanted
//! (`forme_change.rs`). Champions' `formeChange` is called with no source, so the
//! `-formechange` line has no `[from]`. Other status moves leave the forme as it is. Only a
//! Pokémon whose species is an Aegislash changes, so one that has the ability another way
//! doesn't. Showdown also skips a Pokémon that has transformed, but Transform isn't
//! ported. The ability can't be suppressed, copied or swapped, which matters only once
//! the moves that do those check Showdown's flags.

use crate::effects::Hooks;
use crate::modify_move::ModifyMove;
use crate::{FormeLasts, SpeciesId, forme_change};
use ps_data::MoveCategory;

pub(super) const HOOKS: Hooks = Hooks {
    modify_move: Some(ModifyMove {
        priority: 1,
        run: |battle, _, user, _, usable| {
            let species = battle.patch.pokedex[battle.state.pokemon(user).species().data_id()];
            if species.base_species.as_deref().unwrap_or(&species.name) != "Aegislash" {
                return Ok(true);
            }
            let shield = usable.id.as_str() == "kingsshield";
            if usable.category == MoveCategory::Status && !shield {
                return Ok(true);
            }
            let wanted = if shield {
                "Aegislash"
            } else {
                "Aegislash-Blade"
            };
            if species.name == wanted {
                return Ok(true);
            }
            let forme = SpeciesId::new(&ps_data::to_id(wanted)).expect("Aegislash's formes exist");
            forme_change::change_forme(battle, user, forme, None, FormeLasts::WhileOnField)?;
            Ok(true)
        },
    }),
    ..Hooks::NONE
};
