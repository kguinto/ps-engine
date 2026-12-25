//! Sharpness: raises the power of its holder's slicing moves by half, as the move's `slicing`
//! flag marks them, at priority 19.

use crate::arithmetic::Modifier;
use crate::effects::{BasePower, Hooks};
use ps_data::MoveFlag;

pub(super) const HOOKS: Hooks = Hooks {
    base_power: Some(BasePower {
        priority: 19,
        run: |_, _, hit, _| {
            Ok(super::flagged(hit, MoveFlag::Slicing).then_some(Modifier::ONE_AND_A_HALF))
        },
    }),
    ..Hooks::NONE
};
