//! Not an ability: what the abilities that absorb moves of one type share, such as Volt
//! Absorb, which heals instead, and Lightning Rod, which raises Special Attack. Each is
//! the ability's `onTryHit` (`try_hit.rs`), which Mold Breaker's moves ignore, as it
//! ignores every breakable ability (`broken_abilities.rs`).

use crate::arithmetic::hp_share;
use crate::battle::Battle;
use crate::try_hit::MoveAtTarget;
use crate::{AbilityId, Arg, BoostStat, Effect, LineKind, PokemonId, StepError, TypeName};

/// The `onTryHit` of the abilities that absorb a type, as Volt Absorb's: a move of
/// their type aimed at their holder by someone else does nothing to it. `act` says
/// whether the ability did anything instead, as healing or raising a stat; if not, the
/// holder is immune, `-immune|…|[from] ability: …`. Either way the move goes no further at it.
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

/// Sap Sipper's way of absorbing a move: raising Attack by one, caused by the move's
/// user.
pub(super) fn raise_attack(
    battle: &mut Battle<'_>,
    holder: PokemonId,
    user: PokemonId,
    ability: Effect,
) -> Result<bool, StepError> {
    battle.boost(holder, &[(BoostStat::Atk, 1)], Some(user), ability, false)
}

/// Motor Drive's way of absorbing a move: raising Speed by one, caused by the move's
/// user.
pub(super) fn raise_speed(
    battle: &mut Battle<'_>,
    holder: PokemonId,
    user: PokemonId,
    ability: Effect,
) -> Result<bool, StepError> {
    battle.boost(holder, &[(BoostStat::Spe, 1)], Some(user), ability, false)
}

/// Volt Absorb's, Water Absorb's and Earth Eater's way of absorbing a move: healing a
/// quarter of the holder's maximum HP, naming the move's user as its source (`[of]`).
/// Nothing is healed at full HP.
pub(super) fn heal_quarter(
    battle: &mut Battle<'_>,
    holder: PokemonId,
    user: PokemonId,
    ability: Effect,
) -> Result<bool, StepError> {
    let max = u32::from(battle.state.pokemon(holder).stats().hp);
    Ok(battle.heal(holder, hp_share(max, 1, 4), (ability, user))? > 0)
}
