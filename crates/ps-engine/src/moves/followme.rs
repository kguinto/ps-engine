//! Follow Me and Rage Powder: for the rest of the turn, foes' moves aimed at one Pokémon
//! go to their user instead.
//!
//! Each fails, `-fail` with `[still]`, in singles, as its `onTry` asks for more than one
//! Pokémon on a side. Otherwise it starts a condition on its user for the turn, saying
//! `-singleturn|p1a: Clefable|move: Follow Me`; used again in the same turn, as Instruct
//! can make it, it fails, as the condition has no `onRestart`.
//!
//! The condition's `onFoeRedirectTarget`, at priority 1, draws a foe's move to its holder
//! if the move could have been aimed there, as Showdown's `RedirectTarget` event asks in
//! `getMoveTargets` (`move_drawing.rs`): a move aimed at one Pokémon, a foe or anyone next
//! to its user, even one aimed at the user's own partner, but not a spread move, nor one
//! aimed only at a partner, as Helping Hand is. Nothing is said. Rage Powder doesn't draw
//! the move of a Pokémon immune to powder: a Grass type, or one whose ability, as
//! Overcoat, makes it immune (`status_immunity.rs`). Champions has neither Sky Drop, which
//! would stop both, nor Safety Goggles.
//!
//! It also holds the state structs [`FollowMe`] and [`RagePowder`], which the matching
//! variants of [`Volatile`](crate::conditions::Volatile) wrap.

use crate::moves::HitOutcome;
use serde::{Deserialize, Serialize};

use super::MoveHooks;
use crate::battle::Battle;
use crate::conditions::{ConditionHooks, ConditionKind, Volatile};
use crate::status_guards::Refusal;
use crate::status_immunity::{ImmunityTo, made_immune};
use crate::{Arg, GameType, LineKind, MoveTarget, PokemonId, StepError, TypeName, Visibility};

/// What each condition does beyond drawing moves: it lasts until the end of the turn,
/// and ends saying nothing.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: None,
    end: None,
    no_copy: false,
    visibility: Visibility::Log,
};

pub(super) const FOLLOW_ME: MoveHooks = MoveHooks {
    try_use: Some(try_use),
    try_hit: None,
    hit: |battle, user, _| {
        Ok(HitOutcome::from(start(
            battle,
            user,
            Volatile::FollowMe(FollowMe {}),
        )))
    },
};

pub(super) const RAGE_POWDER: MoveHooks = MoveHooks {
    try_use: Some(try_use),
    try_hit: None,
    hit: |battle, user, _| {
        Ok(HitOutcome::from(start(
            battle,
            user,
            Volatile::RagePowder(RagePowder {}),
        )))
    },
};

/// Each move's `onTry`: it fails unless there's more than one Pokémon on each side.
fn try_use(battle: &mut Battle<'_>, _: PokemonId) -> Option<Refusal> {
    (battle.state.game_type() == GameType::Singles).then_some(Refusal::Loud)
}

/// Starts the condition on its user for the turn, saying so, unless it's there already,
/// as its `volatileStatus` does. Says whether it started.
fn start(battle: &mut Battle<'_>, user: PokemonId, volatile: Volatile) -> bool {
    if battle
        .state
        .pokemon(user)
        .volatiles()
        .contains(volatile.id())
    {
        return false;
    }
    let effect = volatile.effect();
    battle.start_volatile(user, volatile, Some(1));
    let args = vec![battle.pokemon_arg(user), Arg::KindedEffect(effect)];
    battle.add(LineKind::SingleTurn, args);
    true
}

/// Whether one of these conditions on `holder` draws to it the move of `user`, a foe,
/// aimed this way (`kind`), as each one's `onFoeRedirectTarget`: if the move could have
/// been aimed at the holder, and, for Rage Powder, if `user` isn't immune to powder.
///
/// # Errors
///
/// If Showdown's `Immunity` event can't run ([`made_immune`]).
pub(crate) fn draws(
    battle: &mut Battle<'_>,
    holder: PokemonId,
    user: PokemonId,
    kind: MoveTarget,
) -> Result<bool, StepError> {
    let volatiles = battle.state.pokemon(holder).volatiles();
    let rage_powder = volatiles.get::<RagePowder>().is_some();
    if !rage_powder && volatiles.get::<FollowMe>().is_none() {
        return Ok(false);
    }
    if rage_powder && !affected_by_powder(battle, user)? {
        return Ok(false);
    }
    let (Some(from), Some(to)) = (battle.state.position(user), battle.state.position(holder))
    else {
        return Ok(false);
    };
    Ok(super::valid_target(kind, from, to))
}

/// Whether a Pokémon isn't immune to powder, as Showdown's `runStatusImmunity('powder')`:
/// a Grass type is, and so is one an effect makes immune.
fn affected_by_powder(battle: &mut Battle<'_>, pokemon: PokemonId) -> Result<bool, StepError> {
    if battle
        .state
        .pokemon(pokemon)
        .types()
        .contains(&TypeName::Grass)
    {
        return Ok(false);
    }
    Ok(!made_immune(battle, pokemon, ImmunityTo::Powder)?)
}

/// Follow Me's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct FollowMe {}

/// Rage Powder's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct RagePowder {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_with_showdowns_ids() {
        for (volatile, id) in [
            (Volatile::FollowMe(FollowMe {}), "followme"),
            (Volatile::RagePowder(RagePowder {}), "ragepowder"),
        ] {
            let json = serde_json::to_value(&volatile).unwrap();
            assert_eq!(json["id"], id);
            assert_eq!(volatile.effect().name().as_str(), id);
            assert_eq!(serde_json::from_value::<Volatile>(json).unwrap(), volatile);
        }
    }
}
