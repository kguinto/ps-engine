//! Mean Look, and Block, whose code is the same: its target can't switch out while its
//! user is on the field.
//!
//! A Ghost-type target is immune, `-immune|p2a: Banette`, as its `onTryImmunity` asks,
//! which the event runner runs from its hook table (`hit_immunity.rs`). Otherwise it
//! traps its target with a condition linked to its user (`conditions/trapped.rs`), saying
//! `-activate|p1a: Snorlax|trapped`, and fails if the target is trapped that way already
//! or either has fainted. Protect doesn't stop it, as it lacks the `protect` flag.
//!
//! Before 2026.9.9 it has no `onTryImmunity`: the type chart keeps the condition off a
//! Ghost type instead, so the move fails at one, `-fail|p1a: Umbreon`, with `[still]` on
//! its `move` line, as any move that does nothing.

use super::MoveHooks;
use crate::battle::Battle;
use crate::conditions::trapped;
use crate::effects::Hooks;
use crate::moves::HitOutcome;
use crate::trap_pokemon::can_be_trapped;
use crate::{PokemonId, StepError};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, target| Ok(HitOutcome::from(trapped::start(battle, target, user))),
};

/// What it does at the moments the event runner runs: its `onTryImmunity`.
pub(super) const EVENTS: Hooks = Hooks {
    try_immunity: Some(try_immunity),
    ..Hooks::NONE
};

/// Whether it can affect a target: Showdown's `runTrappingImmunity`, as a Ghost type
/// can't be trapped. Before 2026.9.9 it has no such handler, so every target can.
#[allow(clippy::unnecessary_wraps, reason = "every hook has this signature")]
fn try_immunity(
    battle: &mut Battle<'_>,
    target: PokemonId,
    _: PokemonId,
) -> Result<bool, StepError> {
    Ok(!trapped::moves_check_ghosts(battle) || can_be_trapped(battle, target))
}
