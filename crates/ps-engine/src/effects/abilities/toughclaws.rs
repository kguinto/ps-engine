//! Tough Claws: raises the power of its holder's contact moves by 30%, as the move's `contact`
//! flag marks them, at priority 21.

use crate::arithmetic::Modifier;
use crate::effects::{BasePower, Hooks};

pub(super) const HOOKS: Hooks = Hooks {
    base_power: Some(BasePower {
        priority: 21,
        run: |_, _, hit, _| Ok(hit.usable.contact.then_some(Modifier::of(5325))),
    }),
    ..Hooks::NONE
};
