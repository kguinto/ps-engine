//! Stench: gives its holder's attacks a 1 in 10 chance to make their target flinch, as
//! King's Rock does, with the same `onModifyMove` at priority -1
//! (`effects/items/kingsrock.rs`): a side effect after the move's own
//! (`side_effects.rs`), unless the move can already make it flinch, as Dark Pulse can.
//! With King's Rock too, only one chance is added.

use crate::effects::Hooks;
use crate::effects::items::flinch_chance;

pub(super) const HOOKS: Hooks = Hooks {
    added_secondary: Some(flinch_chance),
    ..Hooks::NONE
};
