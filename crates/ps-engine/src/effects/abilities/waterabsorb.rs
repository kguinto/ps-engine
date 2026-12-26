//! Water Absorb: a Water move aimed at its holder by someone else heals it by a quarter
//! of its maximum HP instead, or it's immune if it's at full HP.
//!
//! Showdown's `onTryHit`, before type immunity (`try_hit.rs`), as Volt Absorb's. The
//! heal names the move's user as its source, `[of]`. Mold Breaker's moves ignore it
//! (`broken_abilities.rs`).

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
                TypeName::Water,
                "waterabsorb",
                super::heal_quarter,
            )
        },
    }),
    ..Hooks::NONE
};
