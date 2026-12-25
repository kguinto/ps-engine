//! White Smoke: stops others lowering its holder's stats, as Clear Body does
//! (`keep_out_drops`): every drop someone other than its holder causes is taken out, with
//! `-fail`, unless the change comes from a move with side effects.

use crate::effects::{Hooks, TryBoost};

pub(super) const HOOKS: Hooks = Hooks {
    try_boost: Some(TryBoost {
        priority: 0,
        run: |battle, holder, attempt| {
            super::stat_drops::keep_out_drops(battle, holder, attempt, None, "whitesmoke");
            Ok(())
        },
    }),
    ..Hooks::NONE
};
