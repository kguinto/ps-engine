//! Flower Veil: stops others lowering the stats of Grass types on its holder's side, its
//! holder among them.
//!
//! It takes every drop out of a change to a Grass type's stats that someone other than
//! that Pokémon causes, and says so, with `-block`, unless the change comes from a move
//! with side effects. Showdown's `onAllyTryBoost`, which runs for the holder too.
//!
//! It also keeps statuses and Yawn off those Pokémon. Neither is ported: a status that
//! it would stop stops the battle instead ([`stops_status`]), and Yawn isn't ported.

use std::borrow::Cow;

use crate::battle::Battle;
use crate::effects::{Hooks, TryBoost};
use crate::type_chart;
use crate::{AbilityId, Arg, Effect, LineKind, PokemonId, StatusId, StepError, Tag, TypeName};

pub(super) const HOOKS: Hooks = Hooks {
    ally_try_boost: Some(TryBoost {
        priority: 0,
        run: |battle, holder, attempt| {
            let target = attempt.target;
            let grass = battle
                .state
                .pokemon(target)
                .types()
                .contains(&TypeName::Grass);
            if attempt.source == Some(target) || !grass {
                return Ok(());
            }
            let before = attempt.changes.len();
            attempt.changes.retain(|&(_, change)| change >= 0);
            if attempt.changes.len() == before || attempt.by_move_with_side_effects(battle) {
                return Ok(());
            }
            let flower_veil = AbilityId::new("flowerveil").expect("an ability");
            let of = Arg::Pokemon(battle.pokemon_ref(holder));
            let args = vec![
                Arg::Pokemon(battle.pokemon_ref(target)),
                Arg::Effect(Effect::Ability(flower_veil)),
                Arg::Tag(Tag::Of, Some(Box::new(of))),
            ];
            battle.add(LineKind::Block, args);
            Ok(())
        },
    }),
    ..Hooks::NONE
};

/// Checks whether a status that someone else gives a Grass type would get as far as a
/// Flower Veil on its side, which would stop it: Showdown's `SetStatus` event comes after
/// the checks that it has no status and its types allow this one.
///
/// # Errors
///
/// If it would, as that isn't ported.
pub(crate) fn stops_status(
    battle: &Battle<'_>,
    target: PokemonId,
    status: StatusId,
    source: PokemonId,
) -> Result<(), StepError> {
    let flower_veil = AbilityId::new("flowerveil").expect("an ability");
    let pokemon = battle.state.pokemon(target);
    let grass = pokemon.types().contains(&TypeName::Grass)
        && pokemon.hp() > 0
        && pokemon.status().is_none()
        && !type_chart::immune_to_status(status, pokemon.types());
    let veiled = battle.state.active().into_iter().any(|(_, id)| {
        id.side == target.side
            && !battle.fainted(id)
            && battle.state.pokemon(id).ability() == flower_veil
    });
    // Showdown lets Yawn's sleep through, which needs checking once Yawn is ported.
    if grass && veiled && source != target {
        return Err(StepError::Unported(Cow::Borrowed(
            "ability: Flower Veil stopping a status",
        )));
    }
    Ok(())
}
