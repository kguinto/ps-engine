//! Sheer Force: an attack of its holder's with side effects loses them, and the stat
//! changes it makes to its user, and is 30% stronger. So is a move whose data says
//! Sheer Force boosts it anyway.
//!
//! Showdown takes them out of the move as it's used (`onModifyMove`) and marks it
//! `hasSheerForce`; here the steps that would make them ask [`drops_side_effects`]
//! instead (`side_effects.rs`). Showdown's effects that act after a move's side
//! effects check for it too: Life Orb doesn't hurt its holder then (`attack.rs`).

use ps_data::Move;

use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::effects::{BasePower, Hooks};
use crate::{AbilityId, PokemonId};

pub(super) const HOOKS: Hooks = Hooks {
    base_power: Some(BasePower {
        priority: 21,
        run: |battle, holder, hit, _| {
            let Some(holder) = holder.pokemon() else {
                return Ok(None);
            };
            let boosted = hit.usable.data.has_sheer_force_boost == Some(true);
            let dropped = drops_side_effects(battle, holder, hit.usable.data);
            Ok((boosted || dropped).then_some(Modifier::of(5325)))
        },
    }),
    ..Hooks::NONE
};

/// Whether Sheer Force takes away an attack's side effects, and the changes it makes to
/// its user's stats: the user has it, and the move has side effects and isn't one that
/// Sheer Force boosts anyway.
pub(crate) fn drops_side_effects(battle: &Battle<'_>, user: PokemonId, data: &Move) -> bool {
    let sheer_force = AbilityId::new("sheerforce").expect("an ability");
    battle.state.pokemon(user).ability() == sheer_force
        && (data.secondary.is_some() || data.secondaries.is_some())
        && data.has_sheer_force_boost != Some(true)
}
