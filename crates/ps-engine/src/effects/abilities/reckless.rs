//! Reckless: raises the power of its holder's moves with recoil, or that hurt it when
//! they miss, as High Jump Kick does, by 20%, at priority 23. Struggle's recoil isn't
//! the move's `recoil` in Showdown, so it isn't boosted.

use crate::arithmetic::Modifier;
use crate::effects::{BasePower, Hooks};

pub(super) const HOOKS: Hooks = Hooks {
    base_power: Some(BasePower {
        priority: 23,
        run: |_, _, hit, _| {
            let data = hit.usable.data;
            let reckless = data.recoil.is_some() || data.has_crash_damage == Some(true);
            Ok(reckless.then_some(Modifier::of(4915)))
        },
    }),
    ..Hooks::NONE
};
