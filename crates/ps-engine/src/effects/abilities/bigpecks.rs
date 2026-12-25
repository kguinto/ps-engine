//! Big Pecks: stops others lowering its holder's Defense, as Hyper Cutter does for
//! Attack (`keep_out_drops`): a drop to Defense that someone other than its holder
//! causes is taken out, with `-fail`, unless the change comes from a move with side
//! effects.

use crate::BoostStat;
use crate::effects::{Hooks, TryBoost};

pub(super) const HOOKS: Hooks = Hooks {
    try_boost: Some(TryBoost {
        priority: 0,
        run: |battle, holder, attempt| {
            let stat = Some(BoostStat::Def);
            super::stat_drops::keep_out_drops(battle, holder, attempt, stat, "bigpecks");
            Ok(())
        },
    }),
    ..Hooks::NONE
};
