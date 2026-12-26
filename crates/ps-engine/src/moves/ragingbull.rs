//! Raging Bull: a Normal move that breaks the screens on its target's side, as Brick
//! Break does (`moves/brickbreak.rs`), and whose type follows its user's forme of Paldean
//! Tauros.
//!
//! Its own `onModifyType` picks its type by its user's forme as it's used
//! (`modify_type.rs`): Fighting for the Combat Breed, Fire for the Blaze Breed and Water
//! for the Aqua Breed. Any other user's is left as it was, Normal unless something
//! earlier changed it.

use crate::TypeName;
use crate::effects::Hooks;
use crate::modify_type::ModifyType;

/// Its own handler in the `ModifyType` event.
pub(crate) const EVENTS: Hooks = Hooks {
    modify_type: Some(ModifyType {
        priority: 0,
        run: |battle, user, usable| {
            let species = battle.state.pokemon(user).species().data_id();
            let kind = match battle.patch.pokedex[species].name.as_str() {
                "Tauros-Paldea-Combat" => TypeName::Fighting,
                "Tauros-Paldea-Blaze" => TypeName::Fire,
                "Tauros-Paldea-Aqua" => TypeName::Water,
                _ => return,
            };
            usable.kind = Some(kind);
        },
    }),
    ..Hooks::NONE
};
