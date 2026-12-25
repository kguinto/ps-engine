//! Muscle Band and Wise Glasses: make their holder's physical moves, or its special
//! ones, a tenth stronger (×4505/4096). Showdown runs them at priority 16, so they
//! chain before the items that boost a type (`typeboosters.rs`), which changes the
//! rounding when a Pokémon gets both, as from an ability. They differ only in the
//! category, so they share this file.

use ps_data::MoveCategory;

use crate::arithmetic::Modifier;
use crate::damage::Hit;
use crate::effects::{BasePower, Hooks};

/// Muscle Band, for physical moves.
pub(super) const MUSCLE_BAND: Hooks = Hooks {
    base_power: Some(BasePower {
        priority: 16,
        run: |_, _, hit, _| Ok(boost(hit, MoveCategory::Physical)),
    }),
    ..Hooks::NONE
};

/// Wise Glasses, for special moves.
pub(super) const WISE_GLASSES: Hooks = Hooks {
    base_power: Some(BasePower {
        priority: 16,
        run: |_, _, hit, _| Ok(boost(hit, MoveCategory::Special)),
    }),
    ..Hooks::NONE
};

fn boost(hit: &Hit<'_>, category: MoveCategory) -> Option<Modifier> {
    (hit.usable.data.category == category).then_some(Modifier::of(4505))
}
