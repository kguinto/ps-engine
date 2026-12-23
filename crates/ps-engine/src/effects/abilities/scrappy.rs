//! Scrappy: its holder's Normal and Fighting moves hit Ghost types (`hit_steps.rs`), and
//! Intimidate can't lower its Attack.
//!
//! Showdown's `onModifyMove` makes the move ignore immunity of those two types, so a
//! Ghost type's types neither make it immune nor change the damage. Intimidate's drop is
//! taken out and the ability says so (`blocks_intimidate`).

use crate::effects::{Hooks, TryBoost};

pub(super) const HOOKS: Hooks = Hooks {
    try_boost: Some(TryBoost {
        priority: 0,
        run: |battle, holder, attempt| {
            super::blocks_intimidate(battle, holder, attempt, "scrappy");
            Ok(())
        },
    }),
    ..Hooks::NONE
};
