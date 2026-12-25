//! Technician: raises the power of its holder's attacks by half if their power is 60 or
//! less.
//!
//! It goes first, at priority 30, but Showdown has it look at the power as the
//! multiplier made so far would leave it, which only an effect at the same priority
//! could have changed.

use crate::arithmetic::Modifier;
use crate::effects::{BasePower, Hooks};

pub(super) const HOOKS: Hooks = Hooks {
    base_power: Some(BasePower {
        priority: 30,
        run: |_, _, _, so_far| Ok((so_far.power() <= 60).then_some(Modifier::ONE_AND_A_HALF)),
    }),
    ..Hooks::NONE
};
