//! Storm Drain: draws Water moves aimed at one Pokémon to its holder, and a
//! Water move aimed at its holder by someone else raises its Special Attack instead,
//! or it's immune if that can't go higher.
//!
//! Drawing a move is Showdown's `onAnyRedirectTarget` (`targets.rs`); taking it is its
//! `onTryHit`, before type immunity (`try_hit.rs`). Mold Breaker's moves ignore
//! both (`broken_abilities.rs`).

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
                "stormdrain",
                super::raise_special_attack,
            )
        },
    }),
    redirect: Some(TypeName::Water),
    ..Hooks::NONE
};
