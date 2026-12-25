//! Simple: doubles every change to its holder's stats before the change is capped
//! (Showdown's `onChangeBoost`, `stat_changes.rs`), so a raise of one stage raises by
//! two, as far as the stat can still go. Showdown leaves Z-Power's raises alone, which
//! Champions doesn't have. Mold Breaker's move ignores it.

use crate::effects::Hooks;

pub(super) const HOOKS: Hooks = Hooks {
    change_boost: Some(|_, _, attempt| {
        for (_, change) in &mut attempt.changes {
            *change *= 2;
        }
        Ok(())
    }),
    ..Hooks::NONE
};
