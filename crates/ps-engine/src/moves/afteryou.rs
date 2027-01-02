//! After You: makes its target move straight after the user this turn.
//!
//! On hitting, its `onHit` moves the target's move still to come to the front of the
//! turn's queue (`prioritized.rs`) and says so:
//! `-activate|p1b: Snorlax|move: After You`. It fails, `-fail|p1a: Maushold` and
//! `[still]`, in singles, and against a target with no move still to come, as one that
//! has already moved (`queued_move.rs`). It can be aimed at a foe or the user's ally, and
//! goes through a substitute and protection, by its data.

use super::MoveHooks;
use crate::moves::HitOutcome;
use crate::{Arg, Effect, MoveId};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, _, target| {
        if battle.state.active_per_side() == 1 || !battle.move_up_action_of(target) {
            return Ok(HitOutcome::Failed);
        }
        let after_you = Effect::Move(MoveId::new("afteryou").expect("a move"));
        battle.add_activate(target, Arg::Effect(after_you));
        Ok(HitOutcome::Did)
    },
};
