//! Contrary: turns every change to its holder's stats the other way, raises into drops
//! and drops into raises, before the change is capped (Showdown's `onChangeBoost`,
//! `stat_changes.rs`). So Intimidate raises its holder's Attack, and the effects that
//! keep drops out, such as Clear Body, see the change as turned. Showdown leaves Z-Power's
//! raises alone, which Champions doesn't have. Mold Breaker's move ignores it.

use crate::effects::Hooks;

pub(super) const HOOKS: Hooks = Hooks {
    change_boost: Some(|_, _, attempt| {
        for (_, change) in &mut attempt.changes {
            *change = -*change;
        }
        Ok(())
    }),
    ..Hooks::NONE
};
