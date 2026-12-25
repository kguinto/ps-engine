//! Freeze-Dry: an Ice move that's super effective against Water types.
//!
//! Its own `onEffectiveness` gives it one step, super effective, against the Water type,
//! in place of the type chart's resisted (`damage/effectiveness.rs`), so a Pokémon that's
//! Water and Ground takes it four times over. Its chance to freeze is in its data.

use crate::TypeName;
use crate::damage::Effectiveness;
use crate::effects::Hooks;

/// Its own handler in the `Effectiveness` event.
pub(crate) const EVENTS: Hooks = Hooks {
    effectiveness: Some(Effectiveness {
        priority: 0,
        run: |_, _, defending, _, _| (defending == TypeName::Water).then_some(1),
    }),
    ..Hooks::NONE
};
