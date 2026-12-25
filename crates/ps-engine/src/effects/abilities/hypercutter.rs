//! Hyper Cutter: stops others lowering its holder's Attack.
//!
//! It takes a drop to Attack out of a change that someone other than its holder causes,
//! and says so, with `-fail`, unless the change comes from a move with side effects. As
//! Clear Body, it lets its holder lower its own Attack (`keep_out_drops`).

use crate::BoostStat;
use crate::effects::{Hooks, TryBoost};

pub(super) const HOOKS: Hooks = Hooks {
    try_boost: Some(TryBoost {
        priority: 0,
        run: |battle, holder, attempt| {
            let stat = Some(BoostStat::Atk);
            super::stat_drops::keep_out_drops(battle, holder, attempt, stat, "hypercutter");
            Ok(())
        },
    }),
    ..Hooks::NONE
};
