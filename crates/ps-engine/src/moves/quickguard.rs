//! Quick Guard: for the rest of the turn, moves with raised priority don't reach its
//! user's side.
//!
//! It's a guard on the side (`moves/side_guard.rs`), which stops a move whose priority,
//! as worked out for its use, is above 0 (`move_priority.rs`): one raised by Prankster or
//! Gale Wings is stopped too, but Quick Claw's or Quick Draw's lead in the turn doesn't
//! count, as they change only the move's fraction of priority.

use super::{MoveHooks, side_guard};
use crate::conditions::{QuickGuard, SideCondition};
use crate::effects::Hooks;
use crate::move_priority;
use crate::moves::HitOutcome;
use crate::try_hit::TryHit;
use crate::{Effect, MoveId};

/// What the condition does at the moments the event runner runs: it stops a move with
/// raised priority at a Pokémon on its side, at priority 4.
pub(crate) const EVENTS: Hooks = Hooks {
    try_hit: Some(TryHit {
        priority: 4,
        run: |battle, _, at| {
            if move_priority::of_use(battle, at.user, at.usable) <= 0 {
                return Ok(true);
            }
            side_guard::stop(battle, at, effect())
        },
    }),
    ..Hooks::NONE
};

fn effect() -> Effect {
    Effect::Move(MoveId::new("quickguard").expect("Quick Guard is a move"))
}

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: Some(side_guard::try_use),
    try_hit: None,
    hit: |battle, user, _| {
        let guard = SideCondition::QuickGuard(QuickGuard {});
        side_guard::start(battle, user, guard);
        Ok(HitOutcome::Did)
    },
};
