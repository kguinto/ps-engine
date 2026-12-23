//! Flower Veil: stops others lowering the stats of Grass types on its holder's side, its
//! holder among them.
//!
//! It takes every drop out of a change to a Grass type's stats that someone other than
//! that Pokémon causes, and says so, with `-block`, unless the change comes from a move
//! with side effects. Showdown's `onAllyTryBoost`, which runs for the holder too.
//!
//! It also keeps a status that someone else gives, other than by Yawn, and Yawn's
//! drowsiness off those Pokémon, quietly (Showdown's `onAllySetStatus` and
//! `onAllyTryAddVolatile`, `status_guards.rs`). It says so with `-block` for Yawn, and
//! for a status from a move with no side effects. Synchronize, which it would also name,
//! isn't ported.

use crate::battle::Battle;
use crate::effects::{Hooks, TryBoost};
use crate::set_status::plain_move;
use crate::status_guards::{Attempt, Guard, Refusal, Starting};
use crate::{AbilityId, Arg, Effect, LineKind, PokemonId, Tag, TypeName};

pub(super) const HOOKS: Hooks = Hooks {
    ally_try_boost: Some(TryBoost {
        priority: 0,
        run: |battle, holder, attempt| {
            let target = attempt.target;
            if attempt.source == Some(target) || !grass(battle, target) {
                return Ok(());
            }
            let before = attempt.changes.len();
            attempt.changes.retain(|&(_, change)| change >= 0);
            if attempt.changes.len() == before || attempt.by_move_with_side_effects(battle) {
                return Ok(());
            }
            let of = Arg::Pokemon(battle.pokemon_ref(holder));
            let args = vec![
                Arg::Pokemon(battle.pokemon_ref(target)),
                Arg::Effect(flower_veil()),
                Arg::Tag(Tag::Of, Some(Box::new(of))),
            ];
            battle.add(LineKind::Block, args);
            Ok(())
        },
    }),
    ally_stop_starting: Some(Guard { refuses, refuse }),
    ..Hooks::NONE
};

fn flower_veil() -> Effect {
    Effect::Ability(AbilityId::new("flowerveil").expect("an ability"))
}

fn grass(battle: &Battle<'_>, target: PokemonId) -> bool {
    battle
        .state
        .pokemon(target)
        .types()
        .contains(&TypeName::Grass)
}

/// Whether it keeps something off a Grass type on its side: a status someone else gives,
/// unless it comes from Yawn, or Yawn's drowsiness.
fn refuses(battle: &Battle<'_>, _: PokemonId, attempt: &Attempt) -> bool {
    grass(battle, attempt.target)
        && match attempt.what {
            Starting::Status(_) => attempt.source != attempt.target && !attempt.by_yawn(),
            Starting::Volatile(id) => id == "yawn",
        }
}

/// Refuses quietly, saying so for Yawn, or for a status from a move with no side effects.
fn refuse(battle: &mut Battle<'_>, holder: PokemonId, attempt: &Attempt) -> Refusal {
    let say = match attempt.what {
        Starting::Status(_) => plain_move(battle, attempt.effect),
        Starting::Volatile(_) => true,
    };
    if say {
        let of = Arg::Pokemon(battle.pokemon_ref(holder));
        let args = vec![
            Arg::Pokemon(battle.pokemon_ref(attempt.target)),
            Arg::Effect(flower_veil()),
            Arg::Tag(Tag::Of, Some(Box::new(of))),
        ];
        battle.add(LineKind::Block, args);
    }
    Refusal::Quiet
}
