//! Clear Body: stops others lowering its holder's stats.
//!
//! It takes every drop out of a change that someone other than its holder causes, and
//! says so, with `-fail`, unless the change comes from a move with side effects, as the
//! abilities like it do (`keep_out_drops`). A change its holder causes itself, such as
//! Close Combat's, goes ahead.

use crate::effects::{Hooks, TryBoost};

pub(super) const HOOKS: Hooks = Hooks {
    try_boost: Some(TryBoost {
        priority: 0,
        run: |battle, holder, attempt| {
            super::stat_drops::keep_out_drops(battle, holder, attempt, None, "clearbody");
            Ok(())
        },
    }),
    ..Hooks::NONE
};
