//! Grav Apple: half as strong again while Gravity is there.
//!
//! Its own `onBasePower` strengthens it, sorted with the user's other handlers in the
//! `BasePower` event (`damage/base_power.rs`).

use crate::arithmetic::Modifier;
use crate::effects::{BasePower, Hooks};

/// Its own handler in the `BasePower` event.
pub(crate) const EVENTS: Hooks = Hooks {
    base_power: Some(BasePower {
        priority: 0,
        run: |battle, _, _, _| Ok(super::gravity::on(battle).then_some(Modifier::ONE_AND_A_HALF)),
    }),
    ..Hooks::NONE
};
