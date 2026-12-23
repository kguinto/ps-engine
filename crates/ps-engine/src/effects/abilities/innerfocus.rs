//! Inner Focus: keeps its holder from flinching, and keeps Intimidate from lowering its
//! Attack.
//!
//! A side effect that would make its holder flinch does nothing, silently
//! (`side_effects.rs`), as Showdown's `onTryAddVolatile`. Intimidate's drop is taken out
//! and the ability says so (`blocks_intimidate`). Mold Breaker would ignore it, but isn't
//! ported.

use crate::effects::{Hooks, TryBoost};

pub(super) const HOOKS: Hooks = Hooks {
    try_boost: Some(TryBoost {
        priority: 0,
        run: |battle, holder, attempt| {
            super::blocks_intimidate(battle, holder, attempt, "innerfocus");
            Ok(())
        },
    }),
    ..Hooks::NONE
};
