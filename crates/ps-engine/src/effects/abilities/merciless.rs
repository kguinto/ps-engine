//! Merciless: its holder's moves always land a critical hit on a poisoned target, badly
//! poisoned included.
//!
//! Its `onModifyCritRatio` makes the stage 5 against such a target, which the
//! calculation brings down to the highest, 4, which always crits (`damage/crit.rs`). The
//! roll is still made. Against any other target it leaves the stage alone.

use crate::StatusId;
use crate::effects::Hooks;

pub(super) const HOOKS: Hooks = Hooks {
    modify_crit_ratio: Some(|battle, _, hit, ratio| {
        let status = battle.state.pokemon(hit.target).status();
        if matches!(status, Some(StatusId::Psn | StatusId::Tox)) {
            5
        } else {
            ratio
        }
    }),
    ..Hooks::NONE
};
