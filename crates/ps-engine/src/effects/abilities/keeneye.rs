//! Keen Eye: stops others lowering its holder's accuracy, and its holder's moves ignore
//! their targets' evasion (`hit_steps.rs`).
//!
//! It takes a drop to accuracy out of a change that someone other than its holder causes,
//! and says so, with `-fail`, unless the change comes from a move with side effects. As
//! Clear Body, it lets its holder lower its own accuracy.

use crate::effects::{Hooks, TryBoost};
use crate::{AbilityId, Arg, BoostStat, Effect, LineKind, Tag};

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
            let of = Arg::Pokemon(battle.pokemon_ref(holder));
            let args = vec![
                Arg::Pokemon(battle.pokemon_ref(holder)),
                Arg::Text("unboost".into()),
                Arg::Stat(BoostStat::Accuracy),
                Arg::Tag(Tag::From, Some(Box::new(from))),
                Arg::Tag(Tag::Of, Some(Box::new(of))),
            ];
            battle.add(LineKind::Fail, args);
            Ok(())
        },
    }),
    ..Hooks::NONE
};
