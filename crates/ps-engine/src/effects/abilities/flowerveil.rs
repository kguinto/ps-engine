//! Flower Veil: stops others lowering the stats of Grass types on its holder's side, its
//! holder among them.
//!
//! It takes every drop out of a change to a Grass type's stats that someone other than
//! that Pokémon causes, and says so, with `-block`, unless the change comes from a move
//! with side effects. Showdown's `onAllyTryBoost`, which runs for the holder too.
//!
//! It also keeps a status that someone else gives, other than by Yawn, and Yawn's
//! drowsiness off those Pokémon, quietly (Showdown's `onAllySetStatus` and
//! `onAllyTryAddVolatile`, run by the event runner, `status_guards.rs`). It says so
//! with `-block` for Yawn, and for a status from a move with no side effects.
//! Synchronize, which it would also name, isn't ported.

use crate::battle::Battle;
use crate::effects::{Hooks, TryBoost};
use crate::set_status::plain_move;
use crate::status_guards::{Refusal, Starting};
use crate::trace::Bearer;
use crate::{AbilityId, Arg, Effect, LineKind, PokemonId, TypeName};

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
            let of = battle.pokemon_arg(holder);
            let args = vec![
                battle.pokemon_arg(target),
                Arg::Effect(flower_veil()),
                Arg::of(of),
            ];
            battle.add(LineKind::Block, args);
            Ok(())
        },
    }),
    ally_set_status: Some(|battle, holder, attempt| {
        let by_other = attempt.source != attempt.target && !attempt.by_yawn();
        if !grass(battle, attempt.target) || !by_other {
            return Ok(None);
        }
        if plain_move(battle, attempt.effect) {
            say_blocked(battle, holder, attempt.target);
        }
        Ok(Some(Refusal::Quiet))
    }),
    ally_try_add_volatile: Some(|battle, holder, attempt| {
        if !grass(battle, attempt.target) || attempt.what != Starting::Volatile("yawn") {
            return Ok(None);
        }
        say_blocked(battle, holder, attempt.target);
        Ok(Some(Refusal::Quiet))
    }),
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

/// `-block|p1a: Venusaur|ability: Flower Veil|[of] p1b: Florges`.
fn say_blocked(battle: &mut Battle<'_>, holder: Bearer, target: PokemonId) {
    let holder = holder.pokemon().expect("an ability is held by a Pokémon");
    let of = battle.pokemon_arg(holder);
    let args = vec![
        battle.pokemon_arg(target),
        Arg::Effect(flower_veil()),
        Arg::of(of),
    ];
    battle.add(LineKind::Block, args);
}
