//! Not an ability: what the abilities that absorb moves of one type share, such as Volt
//! Absorb, which heals instead, and Lightning Rod, which raises Special Attack. Each is
//! the ability's `onTryHit` (`try_hit.rs`).

use crate::battle::Battle;
use crate::try_hit::MoveAtTarget;
use crate::{AbilityId, Arg, BoostStat, Effect, LineKind, PokemonId, StepError, TypeName};

/// Volt Absorb's, Lightning Rod's and Storm Drain's `onTryHit`: a move of their type
/// aimed at their holder by someone else does nothing to it. `act` says whether the
/// ability did anything instead, as healing or raising a stat; if not, the holder is
/// immune, `-immune|…|[from] ability: …`. Either way the move goes no further at it.
pub(super) fn absorb(
    battle: &mut Battle<'_>,
    at: &MoveAtTarget<'_>,
    kind: TypeName,
    id: &str,
    act: fn(&mut Battle<'_>, PokemonId, PokemonId, Effect) -> Result<bool, StepError>,
) -> Result<bool, StepError> {
    let (holder, user) = (at.target, at.user);
    if holder == user || at.usable.kind != Some(kind) {
        return Ok(true);
    }
    let ability = Effect::Ability(AbilityId::new(id).expect("an ability"));
    if !act(battle, holder, user, ability)? {
        let args = vec![battle.pokemon_arg(holder), Arg::from_effect(ability)];
        battle.add(LineKind::Immune, args);
    }
    Ok(false)
}

/// Lightning Rod's and Storm Drain's way of absorbing a move: raising Special Attack by
/// one, caused by the move's user.
pub(super) fn raise_special_attack(
    battle: &mut Battle<'_>,
    holder: PokemonId,
    user: PokemonId,
    ability: Effect,
) -> Result<bool, StepError> {
    battle.boost(holder, &[(BoostStat::Spa, 1)], Some(user), ability, false)
}
