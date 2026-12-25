//! Scrappy: its holder's Normal and Fighting moves hit Ghost types, and Intimidate can't
//! lower its Attack.
//!
//! Showdown's `onModifyMove`, at priority -5, which the event runner runs just before
//! the move's line (`modify_move.rs`), makes the move ignore immunity of those two types
//! (`moves::IgnoredImmunity`), so a Ghost type's types neither make it immune nor change
//! the damage (`hit_immunity.rs`). A status move already ignores every type's, as
//! Showdown sets that as it loads the move, so a Ghost-type one such as Spite still
//! affects a Normal type. Intimidate's drop is taken out and the ability says
//! so (`blocks_intimidate`).

use crate::effects::{Hooks, TryBoost};
use crate::modify_move::ModifyMove;
use crate::moves::IgnoredImmunity;

pub(super) const HOOKS: Hooks = Hooks {
    try_boost: Some(TryBoost {
        priority: 0,
        run: |battle, holder, attempt| {
            super::stat_drops::blocks_intimidate(battle, holder, attempt, "scrappy");
            Ok(())
        },
    }),
    modify_move: Some(ModifyMove {
        priority: -5,
        run: |_, _, _, _, usable| {
            if usable.ignored_immunity != IgnoredImmunity::All {
                usable.ignored_immunity = IgnoredImmunity::NormalAndFighting;
            }
            Ok(true)
        },
    }),
    ..Hooks::NONE
};
