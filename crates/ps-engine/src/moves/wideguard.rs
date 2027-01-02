//! Wide Guard: for the rest of the turn, moves that hit everyone next to their user, or
//! every foe next to it, don't reach its user's side.
//!
//! It's a guard on the side (`moves/side_guard.rs`), which stops a move aimed at
//! `allAdjacent` or `allAdjacentFoes`, as Earthquake and Rock Slide are, even in singles,
//! where it hits one Pokémon. A move aimed at one Pokémon, or at a whole side or the
//! field, gets through.

use crate::moves::HitOutcome;
use ps_data::MoveTarget;

use super::{MoveHooks, side_guard};
use crate::conditions::{SideCondition, WideGuard};
use crate::effects::Hooks;
use crate::try_hit::TryHit;
use crate::{Effect, MoveId};

/// What the condition does at the moments the event runner runs: it stops a move that
/// hits more than one Pokémon at a Pokémon on its side, at priority 4.
pub(crate) const EVENTS: Hooks = Hooks {
    try_hit: Some(TryHit {
        priority: 4,
        run: |battle, _, at| {
            if !matches!(
                at.usable.target,
                MoveTarget::AllAdjacent | MoveTarget::AllAdjacentFoes
            ) {
                return Ok(true);
            }
            side_guard::stop(battle, at, effect())
        },
    }),
    ..Hooks::NONE
};

fn effect() -> Effect {
    Effect::Move(MoveId::new("wideguard").expect("Wide Guard is a move"))
}

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: Some(side_guard::try_use),
    try_hit: None,
    hit: |battle, user, _| {
        let guard = SideCondition::WideGuard(WideGuard {});
        side_guard::start(battle, user, guard);
        Ok(HitOutcome::Did)
    },
};
