//! Quash: makes its target move last this turn.
//!
//! On hitting, its `onHit` sends the target's move still to come to the back of the
//! turn's queue (`quashed.rs`) and says so: `-activate|p2a: Toxicroak|move: Quash`. The
//! queue is sorted again once Quash's action is over, behind every other move. It fails,
//! `-fail|p1a: Sableye` and `[still]`, in singles, and against a target with no move
//! still to come, as one that has already moved (`queued_move.rs`).

use super::MoveHooks;
use crate::moves::HitOutcome;
use crate::{Arg, Effect, MoveId};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, _, target| {
        if battle.state.active_per_side() == 1 || !battle.send_to_back(target) {
            return Ok(HitOutcome::Failed);
        }
        let quash = Effect::Move(MoveId::new("quash").expect("a move"));
        battle.add_activate(target, Arg::Effect(quash));
        Ok(HitOutcome::Did)
    },
};
