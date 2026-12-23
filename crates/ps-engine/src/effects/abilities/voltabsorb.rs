//! Volt Absorb: an Electric move aimed at its holder by someone else heals it by a
//! quarter of its maximum HP instead, or it's immune if it's at full HP.
//!
//! Showdown's `onTryHit`, before type immunity (`hit_steps.rs`). The heal names the
//! move's user as its source, `[of]`. Mold Breaker would ignore it, but isn't ported.

use crate::TypeName;
use crate::effects::Hooks;

pub(super) const HOOKS: Hooks = Hooks {
    try_hit: Some(|battle, holder, usable, user| {
        Ok(super::absorb(
            battle,
            holder,
            usable,
            user,
            TypeName::Electric,
            "voltabsorb",
            |battle, holder, user, ability| {
                let max = u32::from(battle.state.pokemon(holder).stats().hp);
                battle.heal(holder, (max / 4).max(1), (ability, user)) > 0
            },
        ))
    }),
    ..Hooks::NONE
};
