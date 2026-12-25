//! Volt Absorb: an Electric move aimed at its holder by someone else heals it by a
//! quarter of its maximum HP instead, or it's immune if it's at full HP.
//!
//! Showdown's `onTryHit`, before type immunity (`try_hit.rs`). The heal names the
//! move's user as its source, `[of]`. Mold Breaker would ignore it, but isn't ported.

use crate::TypeName;
use crate::arithmetic::hp_share;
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
                "voltabsorb",
                |battle, holder, user, ability| {
                    let max = u32::from(battle.state.pokemon(holder).stats().hp);
                    Ok(battle.heal(holder, hp_share(max, 1, 4), (ability, user))? > 0)
                },
            )
        },
    }),
    ..Hooks::NONE
};
