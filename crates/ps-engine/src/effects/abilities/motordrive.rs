//! Motor Drive: an Electric move aimed at its holder by someone else raises its Speed by
//! one instead, or it's immune if its Speed can't go higher.
//!
//! Showdown's `onTryHit`, before type immunity (`try_hit.rs`). Mold Breaker's moves
//! ignore it (`broken_abilities.rs`).

use crate::TypeName;
use crate::effects::Hooks;
use crate::try_hit::TryHit;

pub(super) const HOOKS: Hooks = Hooks {
    try_hit: Some(TryHit {
        priority: 0,
        run: |battle, _, at| {
            super::absorb(
                battle,
                at,
                TypeName::Electric,
                "motordrive",
                super::raise_speed,
            )
        },
    }),
    ..Hooks::NONE
};
