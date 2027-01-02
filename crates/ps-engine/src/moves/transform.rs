//! Transform: its user becomes a copy of its target (`transform.rs`).
//!
//! Its `onHit` is Showdown's `transformInto`, and the move fails if that does, as against
//! a target that has transformed. A target behind a substitute stops it first, as the
//! substitute stops any status move that doesn't get past it. Protect doesn't stop it,
//! as its data says.

use super::MoveHooks;
use crate::moves::HitOutcome;

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, target| {
        battle
            .transform_into(user, target, None)
            .map(HitOutcome::from)
    },
};
