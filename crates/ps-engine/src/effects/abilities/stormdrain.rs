//! Storm Drain: draws Water moves aimed at one Pokémon to its holder, and a
//! Water move aimed at its holder by someone else raises its Special Attack instead,
//! or it's immune if that can't go higher.
//!
//! Drawing a move is Showdown's `onAnyRedirectTarget` (`targets.rs`); taking it is its
//! `onTryHit`, before type immunity (`hit_steps.rs`). Mold Breaker would ignore it, but
//! isn't ported.

use crate::TypeName;
use crate::effects::Hooks;

pub(super) const HOOKS: Hooks = Hooks {
    try_hit: Some(|battle, holder, usable, user| {
        Ok(super::absorb(
            battle,
            holder,
            usable,
            user,
            TypeName::Water,
            "stormdrain",
            super::raise_special_attack,
        ))
    }),
    redirect: Some(TypeName::Water),
    ..Hooks::NONE
};
