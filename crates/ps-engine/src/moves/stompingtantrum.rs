//! Stomping Tantrum and Temper Flare: twice as strong when their user's move last turn
//! failed, as their `basePowerCallback` works out from Showdown's `moveLastTurnResult`
//! (`turn_history.rs`, `move_result.rs`).
//!
//! Only a failure counts: Showdown checks for `false`, so not a turn with no move, nor
//! one spent recharging or charging, nor a move Protect blocked, which give `undefined`
//! or `null`. A status move that reached a target counts by what it did, which the
//! engine doesn't work out yet, so the battle stops after one.

use std::borrow::Cow;

use super::AttackHooks;
use crate::{MoveResult, StepError};

pub(super) const HOOKS: AttackHooks = AttackHooks {
    power: Some(|battle, hit| {
        let base = hit.usable.data.base_power;
        match battle.state.pokemon(hit.user).turn_history().move_last_turn {
            MoveResult::Failed => Ok(base * 2),
            MoveResult::StatusMoveReached => Err(StepError::Unported(Cow::Borrowed(
                "whether a status move that reached a target failed, for Stomping Tantrum",
            ))),
            MoveResult::None | MoveResult::Skipped | MoveResult::Worked => Ok(base),
        }
    }),
    ..AttackHooks::NONE
};
