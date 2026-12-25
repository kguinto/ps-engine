//! King's Rock: gives its holder's attacks a 1 in 10 chance to make their target flinch,
//! as a side effect after the move's own (`side_effects.rs`), unless the move can
//! already make it flinch. Sheer Force takes the move's own away first, so a move whose
//! flinch it takes away gets King's Rock's instead.

use ps_data::{MoveCategory, SecondaryEffect};

use crate::PokemonId;
use crate::battle::Battle;
use crate::effects::Hooks;
use crate::moves::Usable;

pub(super) const HOOKS: Hooks = Hooks {
    added_secondary: Some(flinch_chance),
    ..Hooks::NONE
};

/// A 1 in 10 chance to flinch for an attack that can't already make its target flinch:
/// Showdown's `onModifyMove`, which Stench shares (`effects/abilities/stench.rs`).
pub(crate) fn flinch_chance(
    _: &Battle<'_>,
    _: PokemonId,
    usable: &Usable,
    own: &[&SecondaryEffect],
) -> Option<SecondaryEffect> {
    let flinches = own
        .iter()
        .any(|effect| effect.volatile_status.as_deref() == Some("flinch"));
    (usable.data.category != MoveCategory::Status && !flinches).then(|| SecondaryEffect {
        chance: Some(10),
        volatile_status: Some("flinch".into()),
        boosts: None,
        status: None,
        side_condition: None,
        slot_condition: None,
        pseudo_weather: None,
        terrain: None,
        weather: None,
        self_: None,
        handlers: None,
    })
}
