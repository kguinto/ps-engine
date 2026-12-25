//! Keen Eye: stops others lowering its holder's accuracy, and its holder's moves ignore
//! their targets' evasion (`accuracy.rs`): its `onModifyMove`, at priority 0, run by the
//! event runner just before the move's line (`modify_move.rs`), sets the move's
//! `ignoreEvasion`.
//!
//! It takes a drop to accuracy out of a change that someone other than its holder causes,
//! and says so, with `-fail`, unless the change comes from a move with side effects. As
//! Clear Body, it lets its holder lower its own accuracy (`keep_out_drops`).

use crate::BoostStat;
use crate::effects::{Hooks, TryBoost};
use crate::modify_move::ModifyMove;

pub(super) const HOOKS: Hooks = Hooks {
    try_boost: Some(TryBoost {
        priority: 0,
        run: |battle, holder, attempt| {
            let stat = Some(BoostStat::Accuracy);
            super::stat_drops::keep_out_drops(battle, holder, attempt, stat, "keeneye");
            Ok(())
        },
    }),
    modify_move: Some(IGNORE_EVASION),
    ..Hooks::NONE
};

/// Its `onModifyMove`, which Illuminate shares: the move ignores its targets' evasion.
pub(super) const IGNORE_EVASION: ModifyMove = ModifyMove {
    priority: 0,
    run: |_, _, _, _, usable| {
        usable.ignores_evasion = true;
        Ok(true)
    },
};
