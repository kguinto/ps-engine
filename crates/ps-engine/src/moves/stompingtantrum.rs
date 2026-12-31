//! Stomping Tantrum and Temper Flare: twice as strong when their user's move last turn
//! failed, as their `basePowerCallback` works out from Showdown's `moveLastTurnResult`
//! (`turn_history.rs`, `move_result.rs`).
//!
//! Only a failure counts: Showdown checks for `false`, so not a turn with no move, nor
//! one spent recharging or charging, nor a move Protect blocked, which give `undefined`
//! or `null`. A status move that reached a target failed if it did nothing to any of
//! them (`status_move.rs`).

use super::AttackHooks;
use crate::MoveResult;

pub(super) const HOOKS: AttackHooks = AttackHooks {
    power: Some(|battle, hit| {
        let base = hit.usable.data.base_power;
        match battle.state.pokemon(hit.user).turn_history().move_last_turn {
            MoveResult::Failed => Ok(base * 2),
            MoveResult::None | MoveResult::Skipped | MoveResult::Worked => Ok(base),
        }
    }),
    ..AttackHooks::NONE
};
