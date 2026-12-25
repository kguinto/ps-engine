//! Illuminate: does what Keen Eye does. It stops others lowering its holder's accuracy
//! (`keep_out_drops`), saying so with `-fail` unless the change comes from a move with
//! side effects, and its holder's moves ignore their targets' evasion, through the same
//! `onModifyMove` (`keeneye.rs`).

use crate::BoostStat;
use crate::effects::{Hooks, TryBoost};

pub(super) const HOOKS: Hooks = Hooks {
    try_boost: Some(TryBoost {
        priority: 0,
        run: |battle, holder, attempt| {
            let stat = Some(BoostStat::Accuracy);
            super::stat_drops::keep_out_drops(battle, holder, attempt, stat, "illuminate");
            Ok(())
        },
    }),
    modify_move: Some(super::keeneye::IGNORE_EVASION),
    ..Hooks::NONE
};
