//! Iron Fist: raises the power of its holder's punching moves by 20%, as the move's `punch`
//! flag marks them, at priority 23.

use crate::arithmetic::Modifier;
use crate::effects::{BasePower, Hooks};
use ps_data::MoveFlag;

pub(super) const HOOKS: Hooks = Hooks {
    base_power: Some(BasePower {
        priority: 23,
        run: |_, _, hit, _| Ok(super::flagged(hit, MoveFlag::Punch).then_some(Modifier::of(4915))),
    }),
    ..Hooks::NONE
};
