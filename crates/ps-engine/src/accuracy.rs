//! A move's chance to hit a target, as Showdown's `hitStepAccuracy` works it out
//! before rolling it (`hit_steps.rs`).
//!
//! A move's own code can change its accuracy first, as Thunder's does in rain and sun,
//! then effects change it, such as Compound Eyes, Wide Lens and Bright Powder
//! (`ModifyAccuracy`, with Gravity among them), then stat stages, which Keen Eye's
//! holder's moves ignore for evasion. A one-hit knockout move ignores all of these, and
//! No Guard makes any move hit. Moves that check their accuracy again for each hit use
//! the effects' part too (`multiaccuracy.rs`).

use std::borrow::Cow;

use ps_data::{Accuracy, Ohko};

use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::effects;
use crate::moves::{self, Usable};
use crate::{AbilityId, BoostStat, MoveTarget, PokemonId, StepError, TypeName};

/// A move's chance to hit out of 100, or `None` if it can't miss, as Showdown's
/// `hitStepAccuracy`. Effects change it first, such as the user's Wide Lens and the
/// target's Bright Powder (`ModifyAccuracy`), then its user's accuracy and its target's
/// evasion change it by stage, which Keen Eye's holder ignores. A one-hit knockout move
/// ignores them: it hits 30 times in 100, or Sheer Cold 20 for a user that isn't an Ice
/// type. No Guard still makes any move hit, and so does Toxic used by a Poison type,
/// once the effects have had their say.
pub(crate) fn accuracy(
    battle: &Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    target: PokemonId,
) -> Result<Option<u32>, StepError> {
    // A move's own code can change its accuracy first, as Thunder's in rain.
    let changed = usable
        .attack
        .and_then(|hooks| hooks.accuracy)
        .and_then(|accuracy| accuracy(battle, user, target));
    let Accuracy::Percent(accuracy) = changed.unwrap_or(usable.data.accuracy) else {
        return Ok(None);
    };
    if usable.data.target == MoveTarget::Self_ {
        return Ok(None);
    }
    let has = |id: PokemonId, ability: &str| {
        battle.state.pokemon(id).ability() == AbilityId::new(ability).expect("an ability")
    };
    if let Some(ohko) = usable.data.ohko {
        if has(user, "noguard") || has(target, "noguard") {
            return Ok(None);
        }
        let ice_user = battle.state.pokemon(user).types().contains(&TypeName::Ice);
        return Ok(Some(if ohko == Ohko::Ice && !ice_user {
            20
        } else {
            30
        }));
    }
    // No Guard makes moves by or at its holder always hit.
    if has(user, "noguard") || has(target, "noguard") {
        return Ok(None);
    }
    let mut accuracy = modified(battle, usable, user, target)?.apply(u32::from(accuracy));
    // Toxic by a Poison type: Showdown skips the `Accuracy` event for it from generation
    // 8 on, which Champions is past, but runs `ModifyAccuracy` first.
    if usable.id.as_str() == "toxic"
        && battle
            .state
            .pokemon(user)
            .types()
            .contains(&TypeName::Poison)
    {
        return Ok(None);
    }
    let mut net = i32::from(battle.state.pokemon(user).boosts().get(BoostStat::Accuracy));
    // Keen Eye makes its holder's moves ignore evasion, as Showdown's `onModifyMove`.
    if usable.data.ignore_evasion != Some(true) && !has(user, "keeneye") {
        net -= i32::from(
            battle
                .state
                .pokemon(target)
                .boosts()
                .get(BoostStat::Evasion),
        );
    }
    let net = net.clamp(-6, 6);
    let stage = net.unsigned_abs();
    // Showdown: accuracy * (3 + stage) / 3 raised, accuracy * 3 / (3 + stage) lowered,
    // rounded down.
    if net > 0 {
        accuracy = accuracy * (3 + stage) / 3;
    } else if net < 0 {
        accuracy = accuracy * 3 / (3 + stage);
    }
    Ok(Some(accuracy))
}

/// What the target's and the user's effects and Gravity make of a move's accuracy
/// together, as Showdown's `ModifyAccuracy` event.
pub(crate) fn modified(
    battle: &Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    target: PokemonId,
) -> Result<Modifier, StepError> {
    let mut gathered = Vec::new();
    for holder in [target, user] {
        for (effect, hooks) in effects::of(battle, holder) {
            let hook = if holder == target {
                hooks.modify_accuracy
            } else {
                hooks.source_modify_accuracy
            };
            if let Some(hook) = hook {
                let speed = battle.state.pokemon(holder).recorded_speed();
                let key = (
                    -i32::from(hook.priority),
                    -speed,
                    effects::sub_order(effect),
                );
                gathered.push((key, holder, hook));
            }
        }
    }
    gathered.sort_by_key(|&(key, ..)| key);
    // Two multipliers chain to the same result in either order; three might not. This
    // event isn't run by the event runner yet, which would roll for the tie.
    if gathered.len() > 2 && gathered.windows(2).any(|w| w[0].0 == w[1].0) {
        return Err(StepError::Unported(Cow::Borrowed(
            "a tie in the order of effects that change accuracy",
        )));
    }
    let by_effects = gathered
        .into_iter()
        .filter_map(|(_, holder, hook)| {
            (hook.run)(battle, holder, usable).map(|m| (hook.priority, m))
        })
        .collect();
    Ok(chain_with_gravity(
        by_effects,
        moves::gravity::accuracy(battle),
    ))
}

/// Chains the Pokémon's effects' multipliers, in order with their priorities, and
/// Gravity's, if it's there. Gravity, a condition on the field, has priority 0 and sorts
/// as if it had a Speed of 0: after the Pokémon's effects at 0 or above, before those
/// below, such as Compound Eyes's at -1 and Wide Lens's at -2. Each chain is rounded, so
/// the order can matter.
fn chain_with_gravity(by_effects: Vec<(i8, Modifier)>, gravity: Option<Modifier>) -> Modifier {
    let (first, after): (Vec<_>, Vec<_>) = by_effects
        .into_iter()
        .partition(|(priority, _)| *priority >= 0);
    let chain = |from, list: Vec<(i8, Modifier)>| {
        list.into_iter().map(|(_, m)| m).fold(from, Modifier::chain)
    };
    let modifier = chain(Modifier::ONE, first);
    let modifier = gravity.map_or(modifier, |gravity| modifier.chain(gravity));
    chain(modifier, after)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gravity_chains_before_effects_at_negative_priority() {
        // Compound Eyes (-1) and Wide Lens (-2) under Gravity: Showdown's order gives
        // 9780; Gravity last would give 9781.
        let effects = vec![(-1, Modifier::of(5325)), (-2, Modifier::of(4505))];
        let chained = chain_with_gravity(effects, Some(Modifier::of(6840)));
        assert_eq!(chained, Modifier::of(9780));
    }
}
