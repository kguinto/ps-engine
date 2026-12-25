//! Moves that crash, as High Jump Kick, Axe Kick and Supercell Slam do: their user
//! loses half its maximum HP when the move reaches none of its targets.
//!
//! Showdown's `onMoveFail` runs when the move fails once it has somebody to aim at: a
//! miss, a target immune to its type, as a Ghost type is to High Jump Kick, Protect, or
//! a first hit that affects nobody (`attack.rs`). A move with nobody to aim at, or one
//! that Gravity stops before it's used, doesn't crash. The damage is half the user's
//! maximum HP, rounded down as Showdown's `damage` takes whole HP, and at least 1. It
//! comes from a condition named after the move, which doesn't exist, so the log shows
//! the move's id (`[from] highjumpkick`), and Magic Guard stops it, as it isn't a move's
//! damage (`hp_loss.rs`). Emergency Exit after the crash isn't ported: the engine stops
//! at the end of the action if the crash takes its holder past half
//! (`emergency_exit.rs`). Axe Kick's chance to confuse is in its data
//! (`side_effects.rs`), and Reckless powers these moves up
//! (`effects/abilities/reckless.rs`).

use super::AttackHooks;
use crate::battle::Battle;
use crate::moves::Usable;
use crate::{ConditionId, Effect, PokemonId, StepError};

pub(super) const HOOKS: AttackHooks = AttackHooks {
    move_fail: Some(crash),
    ..AttackHooks::NONE
};

/// Hurts the user of a move that failed by half its maximum HP, rounded down, from a
/// condition named after the move.
fn crash(battle: &mut Battle<'_>, usable: &Usable, user: PokemonId) -> Result<(), StepError> {
    let max = u32::from(battle.state.pokemon(user).stats().hp);
    let cause = ConditionId::new(usable.id.as_str())
        .expect("every move that crashes has its id among the conditions");
    battle.damage(
        user,
        (max / 2).max(1),
        Some((Effect::Condition(cause), user)),
    )?;
    Ok(())
}
