//! Steel Beam: costs its user half its maximum HP, rounded, whether it hits or not.
//!
//! The cost after a hit is in its data (`mindBlownRecoil`), and `attack.rs` takes it
//! after the hits. Its code takes it when the move reaches none of its targets, as
//! Showdown's `onMoveFail`; a move with nobody to aim at fails before that, and costs
//! nothing.

use super::AttackHooks;
use crate::MoveId;

pub(super) const HOOKS: AttackHooks = AttackHooks {
    move_fail: Some(|battle, user| {
        let id = MoveId::new("steelbeam").expect("Steel Beam is a move");
        crate::drain_and_recoil::half_hp_recoil(battle, user, id);
    }),
    ..AttackHooks::NONE
};
