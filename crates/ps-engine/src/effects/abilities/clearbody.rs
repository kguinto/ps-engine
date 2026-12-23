//! Clear Body: stops others lowering its holder's stats.
//!
//! It takes every drop out of a change that someone other than its holder causes, and
//! says so, with `-fail`, unless the change comes from a move with side effects. A
//! change its holder causes itself, such as Close Combat's, goes ahead. Showdown also
//! stays quiet for Octolock, which Champions doesn't have.

use crate::effects::{Hooks, TryBoost};
use crate::{AbilityId, Arg, Effect, LineKind, Tag};

pub(super) const HOOKS: Hooks = Hooks {
    try_boost: Some(TryBoost {
        priority: 0,
        run: |battle, holder, attempt| {
            if attempt.source == Some(holder) {
                return Ok(());
            }
            let before = attempt.changes.len();
            attempt.changes.retain(|&(_, change)| change >= 0);
            if attempt.changes.len() == before || attempt.by_move_with_side_effects(battle) {
                return Ok(());
            }
            let clear_body = AbilityId::new("clearbody").expect("an ability");
            let from = Arg::Effect(Effect::Ability(clear_body));
            let of = Arg::Pokemon(battle.pokemon_ref(holder));
            let args = vec![
                Arg::Pokemon(battle.pokemon_ref(holder)),
                Arg::Text("unboost".into()),
                Arg::Tag(Tag::From, Some(Box::new(from))),
                Arg::Tag(Tag::Of, Some(Box::new(of))),
            ];
            battle.add(LineKind::Fail, args);
            Ok(())
        },
    }),
    ..Hooks::NONE
};
