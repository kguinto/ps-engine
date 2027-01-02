//! Sheer Force: an attack of its holder's with side effects loses them, and the stat
//! changes it makes to its user, and is 30% stronger. So is a move whose data says
//! Sheer Force boosts it anyway.
//!
//! Showdown decides it once, as the move is used: its `onModifyMove`, run by the event
//! runner (`modify_move.rs`), takes them out of a move that has side effects and marks
//! it `hasSheerForce`. The engine keeps that mark on the move being used
//! ([`ActiveMove`](crate::broken_abilities::ActiveMove)), and everything that reads
//! `hasSheerForce` asks [`took_side_effects`]: the steps that would roll the side
//! effects and make the stat changes (`side_effects.rs`), the move's own code that acts
//! only with them, as Stone Axe's (`moves/ceaselessedge.rs`), and the power boost. So
//! a move used with Sheer Force stays without them even if its user's ability changes
//! partway through, as Wandering Spirit swaps it on contact.
//!
//! Some of Showdown's steps after the hits ask `suppressingSecondaries` instead, which
//! also needs the user to still have Sheer Force ([`suppresses_secondaries`]): Life Orb
//! doesn't hurt its holder then (`attack.rs`).

use crate::PokemonId;
use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::effects::{BasePower, Hooks};
use crate::modify_move::ModifyMove;

pub(super) const HOOKS: Hooks = Hooks {
    modify_move: Some(ModifyMove {
        priority: 0,
        run: |battle, _, _, _, usable| {
            let data = usable.data;
            let takes = (data.secondary.is_some() || data.secondaries.is_some())
                && data.has_sheer_force_boost != Some(true);
            if takes && let Some(active) = battle.active_move.as_mut() {
                active.sheer_force = true;
            }
            Ok(true)
        },
    }),
    base_power: Some(BasePower {
        priority: 21,
        run: |battle, holder, hit, _| {
            if holder.pokemon().is_none() {
                return Ok(None);
            }
            let boosted = hit.usable.data.has_sheer_force_boost == Some(true);
            Ok((boosted || took_side_effects(battle)).then_some(Modifier::of(5325)))
        },
    }),
    ..Hooks::NONE
};

/// Whether Sheer Force took the side effects of the move being used away, and the
/// changes it makes to its user's stats, as the move was used: Showdown's
/// `move.hasSheerForce`.
pub(crate) fn took_side_effects(battle: &Battle<'_>) -> bool {
    battle.active_move.is_some_and(|active| active.sheer_force)
}

/// Whether Sheer Force stops what Showdown runs after a move's side effects for `user`'s
/// move: it took them away ([`took_side_effects`]), and `user` still has the ability, as
/// Showdown's `suppressingSecondaries`.
pub(crate) fn suppresses_secondaries(battle: &Battle<'_>, user: PokemonId) -> bool {
    took_side_effects(battle) && battle.ability_works(user, "sheerforce")
}
