//! Brick Break, and the attacks that work as it does, Psychic Fangs and Raging Bull:
//! each breaks the screens on its target's side before it hits.
//!
//! Their own `onTryHit` runs as the hit is about to reach the target, after the checks
//! that the move can affect it (Protect, type immunity, accuracy) and before a
//! substitute can take the hit (`one_hit.rs`), so the screens break even when the
//! target's substitute takes the hit, but not when the move misses or doesn't affect the
//! target. It ends Reflect, Light Screen and Aurora Veil on the target's side, in that
//! order, each saying so as it does when it runs out:
//! `-sideend|p2: Blue|Reflect`, then `-sideend|p2: Blue|move: Light Screen`. That's the
//! target's side, whoever's it is, so one aimed at an ally breaks its user's own.
//! Raging Bull's type also changes with its user's forme (`moves/ragingbull.rs`).

use super::AttackHooks;
use crate::battle::Battle;
use crate::conditions::At;
use crate::{PokemonId, SideId};

/// The conditions on a side that break, in the order Showdown ends them: Reflect, Light
/// Screen and Aurora Veil.
pub(crate) const SCREENS: [&str; 3] = ["reflect", "lightscreen", "auroraveil"];

/// The hooks of each of the moves: breaking screens as the hit is about to land.
pub(super) const HOOKS: AttackHooks = AttackHooks {
    try_hit: Some(|battle, _, target: PokemonId| {
        break_screens(battle, target.side);
        Ok(())
    }),
    ..AttackHooks::NONE
};

/// Ends the screens on a side, each with its end handler, which says so.
fn break_screens(battle: &mut Battle<'_>, side: SideId) {
    for id in SCREENS {
        battle.end_condition(At::Side(side, id));
    }
}
