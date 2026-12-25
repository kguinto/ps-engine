//! Venoshock and Barb Barrage: twice as strong against a poisoned target, badly or not.
//!
//! Their own `onBasePower` doubles them, sorted with the user's other handlers in the
//! `BasePower` event (`damage/base_power.rs`).

use crate::StatusId;
use crate::arithmetic::Modifier;
use crate::effects::{BasePower, Hooks};

/// Their own handler in the `BasePower` event.
pub(crate) const EVENTS: Hooks = Hooks {
    base_power: Some(BasePower {
        priority: 0,
        run: |battle, _, hit, _| {
            let status = battle.state.pokemon(hit.target).status();
            let poisoned = matches!(status, Some(StatusId::Psn | StatusId::Tox));
            Ok(poisoned.then_some(Modifier::DOUBLE))
        },
    }),
    ..Hooks::NONE
};
