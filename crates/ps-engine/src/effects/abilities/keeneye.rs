//! Keen Eye: stops others lowering its holder's accuracy, and its holder's moves ignore
//! their targets' evasion (`accuracy.rs`): its `onModifyMove`, at priority 0, run by the
//! event runner just before the move's line (`modify_move.rs`), sets the move's
//! `ignoreEvasion`.
//!
//! It takes a drop to accuracy out of a change that someone other than its holder causes,
//! and says so, with `-fail`, unless the change comes from a move with side effects. As
//! Clear Body, it lets its holder lower its own accuracy.

use crate::effects::{Hooks, TryBoost};
use crate::modify_move::ModifyMove;
use crate::{AbilityId, Arg, BoostStat, Effect, LineKind};

pub(super) const HOOKS: Hooks = Hooks {
    try_boost: Some(TryBoost {
        priority: 0,
        run: |battle, holder, attempt| {
            if attempt.source == Some(holder) {
                return Ok(());
            }
            let before = attempt.changes.len();
            attempt
                .changes
                .retain(|&(stat, change)| stat != BoostStat::Accuracy || change >= 0);
            if attempt.changes.len() == before || attempt.by_move_with_side_effects(battle) {
                return Ok(());
            }
            let keen_eye = AbilityId::new("keeneye").expect("an ability");
            let from = Arg::Effect(Effect::Ability(keen_eye));
            let of = battle.pokemon_arg(holder);
            let args = vec![
                battle.pokemon_arg(holder),
                Arg::Text("unboost".into()),
                Arg::Stat(BoostStat::Accuracy),
                Arg::from_arg(from),
                Arg::of(of),
            ];
            battle.add(LineKind::Fail, args);
            Ok(())
        },
    }),
    modify_move: Some(ModifyMove {
        priority: 0,
        run: |_, _, _, usable| {
            usable.ignores_evasion = true;
            Ok(())
        },
    }),
    ..Hooks::NONE
};
