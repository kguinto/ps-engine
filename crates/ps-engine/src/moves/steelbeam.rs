//! Steel Beam: costs its user half its maximum HP, rounded, whether it hits or not.
//!
//! The cost after a hit is in its data (`mindBlownRecoil`), and `attack.rs` takes it
//! after the hits. Its code takes it when the move reaches none of its targets, as
//! Showdown's `onMoveFail`, but not when Parental Bond has made it hit twice, as that
//! code passes over a move that hits more than once; a move with nobody to aim at fails
//! before that, and costs nothing.
//!
//! The Showdown each patch before 2026.6.17 is checked against takes the cost elsewhere,
//! once, and with `instafaint`, so a user it leaves with no HP faints at once, before
//! anyone queued to faint before it (`faint.rs`): when Steel Beam knocks out its
//! target's side's last Pokémon and the cost its user's, the target's side wins. The
//! move keeps a mark that the
//! cost is owed (`mindBlownRecoil`), which `TryMove` stopping the move takes away. A hit
//! that doesn't fail takes the cost straight after it, before the check for effects
//! waiting to act (`one_hit.rs`), even a hit on a substitute or one that did no damage.
//! Otherwise, as when it misses or has nobody to aim at, its `onAfterMove` takes it,
//! unless Parental Bond has made it hit twice.

use super::AttackHooks;
use crate::after_move::AfterMove;
use crate::battle::Battle;
use crate::effects::Hooks;
use crate::{MoveId, PatchId, PokemonId, StepError, emergency_exit};

/// The first patch whose Showdown takes the cost after the hits, from `onMoveFail` when
/// the move reaches nobody, and without `instafaint`.
pub(crate) const COST_AFTER_HITS_FROM: PatchId = PatchId {
    year: 2026,
    month: 6,
    day: 17,
};

fn id() -> MoveId {
    MoveId::new("steelbeam").expect("Steel Beam is a move")
}

pub(super) const HOOKS: AttackHooks = AttackHooks {
    move_fail: Some(|battle, usable, user| {
        if usable.parental_bond || battle.state.patch() < COST_AFTER_HITS_FROM {
            return Ok(());
        }
        crate::drain_and_recoil::half_hp_recoil(battle, user, id())
    }),
    ..AttackHooks::NONE
};

/// The move's own `onAfterMove`, before [`COST_AFTER_HITS_FROM`]: the cost, if no hit
/// took it.
pub(super) const EVENTS: Hooks = Hooks {
    after_move: Some(AfterMove {
        priority: 0,
        run: |battle, user, usable| {
            if usable.parental_bond {
                return Ok(());
            }
            pay_if_owed(battle, user)
        },
    }),
    ..Hooks::NONE
};

/// Before [`COST_AFTER_HITS_FROM`], `TryMove` stopping the move clears the mark.
pub(crate) fn stopped(battle: &mut Battle<'_>) {
    if let Some(active) = &mut battle.active_move {
        active.recoil_owed = false;
    }
}

/// Takes the cost with `instafaint`, then the `EmergencyExit` event runs for the user,
/// if the move being used still owes it before [`COST_AFTER_HITS_FROM`], as after a hit
/// that didn't fail.
///
/// # Errors
///
/// If the user's effects return one as it loses HP or faints.
pub(crate) fn pay_if_owed(battle: &mut Battle<'_>, user: PokemonId) -> Result<(), StepError> {
    if battle.state.patch() >= COST_AFTER_HITS_FROM {
        return Ok(());
    }
    let Some(active) = &mut battle.active_move else {
        return Ok(());
    };
    if !active.recoil_owed {
        return Ok(());
    }
    active.recoil_owed = false;
    let before = battle.state.pokemon(user).hp();
    crate::drain_and_recoil::half_hp_recoil(battle, user, id())?;
    battle.instafaint(user, before)?;
    emergency_exit::after_user_damage(battle, user, before)
}
