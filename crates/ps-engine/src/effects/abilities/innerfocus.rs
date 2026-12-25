//! Inner Focus: keeps its holder from flinching, and keeps Intimidate from lowering its
//! Attack.
//!
//! A flinch doesn't start on its holder, silently: Showdown's `onTryAddVolatile`, run by
//! the event runner (`status_guards.rs`). Intimidate's drop is taken out
//! and the ability says so (`blocks_intimidate`). Mold Breaker would ignore it, but isn't
//! ported.

use crate::effects::{Hooks, TryBoost};
use crate::status_guards::{Refusal, Starting};

pub(super) const HOOKS: Hooks = Hooks {
    try_boost: Some(TryBoost {
        priority: 0,
        run: |battle, holder, attempt| {
            super::stat_drops::blocks_intimidate(battle, holder, attempt, "innerfocus");
            Ok(())
        },
    }),
    try_add_volatile: Some(|_, _, attempt| {
        Ok((attempt.what == Starting::Volatile("flinch")).then_some(Refusal::Quiet))
    }),
    ..Hooks::NONE
};
