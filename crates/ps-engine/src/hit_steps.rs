//! The steps that decide whether a move reaches each of its targets: Showdown's
//! `hitStepInvulnerabilityEvent`, `hitStepTryHitEvent`, `hitStepTypeImmunity`,
//! `hitStepAccuracy` and `hitStepBreakProtect`, in that order.
//!
//! First, a target in the middle of a two-turn move, such as Bounce, dodges most moves
//! (`two_turn.rs`), which is written as a miss, as for accuracy below.
//!
//! Each step goes through every target before the next starts, so a spread move's
//! `-immune` lines all come before its accuracy rolls. A status move's own check that it
//! can hit, as Helping Hand's and Disable's, isn't one of these steps: Showdown runs it
//! as the move hits, after accuracy (`use_move.rs`). Target by target, Psychic Terrain
//! stops a move with raised priority at a grounded foe, then Protect stops a move with its
//! flag, each saying so with `-activate`, then the targets' effects can stop it
//! (Sturdy's, Volt Absorb's), as Showdown's `TryHit` handlers at priorities 4, 3 and 0.
//! Then the target's types can make it immune, then a Grass type is immune to a powder
//! move such as Spore, then the move's own check can make it immune, as Mean Look's for
//! a Ghost type, then a Dark type to a move made faster by Prankster
//! (`hit_immunity.rs`), and then accuracy is rolled for each target, unless the move
//! can't miss, as it can't once a target's Flash Fire has taken it. A move's own code
//! can change its accuracy first, as Thunder's does in rain and sun, then effects
//! change it, such as Compound Eyes, Wide Lens and Bright Powder, then stat stages,
//! which Keen Eye's holder's moves ignore for evasion. A one-hit knockout move's own
//! immunity comes just before its accuracy. A miss is written as `-miss`; a move aimed
//! at one Pokémon also gets `[miss]` on its `move` line. Last, a move such as Feint
//! ends its targets' Protect.

use std::borrow::Cow;

use ps_data::{Accuracy, MoveFlag, Ohko};

use crate::Handler;
use crate::battle::Battle;
use crate::conditions::{At, Protect, Terrain};
use crate::effects;
use crate::grounded::Grounded;
use crate::hit_immunity;
use crate::modifier::Modifier;
use crate::moves::{self, Usable};
use crate::trace::Holding;
use crate::two_turn;
use crate::{
    AbilityId, Arg, BoostStat, Effect, LineKind, MoveId, MoveTarget, PokemonId, RollId, StepError,
    Tag, TypeName,
};

/// The targets the move reaches, in order, writing why it didn't reach the others.
/// `name` names the accuracy roll for a target.
///
/// # Errors
///
/// If a roll can't be made, or a step needs something that isn't ported.
pub(crate) fn reached(
    battle: &mut Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    targets: &[PokemonId],
    spread: bool,
    name: impl Fn(&Battle<'_>, PokemonId) -> RollId,
) -> Result<Vec<PokemonId>, StepError> {
    let mut in_reach = Vec::new();
    for &target in targets {
        if two_turn::dodges(battle, usable, user, target) {
            miss(battle, user, target, spread);
        } else {
            in_reach.push(target);
        }
    }
    let targets = &in_reach[..];
    // Showdown's `TryHit` event, target by target: Psychic Terrain at priority 4, then
    // Protect at 3, then the targets' effects, as Sturdy does for a one-hit knockout move.
    let mut tried = Vec::new();
    // Once Flash Fire takes the move, it can't miss any other target.
    let mut sure = false;
    for &target in targets {
        if psychic_terrain_stops(battle, usable, user, target)
            || protect_stops(battle, usable, user, target)?
        {
            continue;
        }
        if try_hit_effects(battle, usable, user, target)? {
            tried.push(target);
        } else {
            sure |= effects::flash_fire_took(battle, usable, user, target);
        }
    }
    let targets = &tried[..];
    let mut left = Vec::new();
    for &target in targets {
        if hit_immunity::immunity(battle, usable, user, target) {
            left.push(target);
        }
    }
    let mut affected = Vec::new();
    for target in left {
        if hit_immunity::powder_affects(battle, usable, user, target)
            && hit_immunity::own_check_affects(battle, usable, target)
            && hit_immunity::prankster_affects(battle, usable, user, target)
        {
            affected.push(target);
        }
    }
    let mut reached = Vec::new();
    for target in affected {
        if !hit_immunity::ohko_affects(battle, usable, target) {
            continue;
        }
        let accuracy = if sure {
            None
        } else {
            accuracy(battle, usable, user, target)?
        };
        let Some(accuracy) = accuracy else {
            reached.push(target);
            continue;
        };
        let id = name(battle, target);
        if battle.dice.chance(id, accuracy, 100)? {
            reached.push(target);
            continue;
        }
        miss(battle, user, target, spread);
    }
    if usable.data.breaks_protect == Some(true) {
        break_protection(battle, usable, &reached)?;
    }
    Ok(reached)
}

/// Writes that the move missed a target: `[miss]` on its `move` line, unless it's a
/// spread move, then `-miss`.
fn miss(battle: &mut Battle<'_>, user: PokemonId, target: PokemonId, spread: bool) {
    if !spread {
        battle.attr_last_move(Tag::Miss, None);
    }
    let args = vec![
        Arg::Pokemon(battle.pokemon_ref(user)),
        Arg::Pokemon(battle.pokemon_ref(target)),
    ];
    battle.add(LineKind::Miss, args);
}

/// Whether Psychic Terrain stops the move at a target, as its `onTryHit`, and says so if
/// it does: a move with raised priority, not aimed at its user, at a foe on the ground.
/// A foe off the ground isn't protected, and Showdown hints at that if the move's own
/// priority is raised.
fn psychic_terrain_stops(
    battle: &mut Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    target: PokemonId,
) -> bool {
    if !battle.state.field().terrain_is(Terrain::PsychicTerrain)
        || moves::priority(&battle.state, user, usable.data) <= 0
        || usable.data.target == MoveTarget::Self_
        || user.side == target.side
    {
        return false;
    }
    let terrain = Effect::Move(MoveId::new("psychicterrain").expect("a move"));
    battle.trace_handler(terrain, Holding::Field, Handler::TryHit);
    if battle.grounded(target) != Grounded::Yes {
        if usable.data.priority > 0 {
            let hint = "Psychic Terrain doesn't affect airborne Pokémon.";
            battle.add(LineKind::Hint, vec![Arg::Text(hint.into())]);
        }
        return false;
    }
    let args = vec![
        Arg::Pokemon(battle.pokemon_ref(target)),
        Arg::Effect(terrain),
    ];
    battle.add(LineKind::Activate, args);
    true
}

/// Whether the target's Protect stops the move, as its `onTryHit`, and says so if it
/// does: a move with Protect's flag, which most moves aimed at others have.
///
/// # Errors
///
/// If the user's ability lets the move through, as Unseen Fist does for a contact move,
/// which isn't ported.
fn protect_stops(
    battle: &mut Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    target: PokemonId,
) -> Result<bool, StepError> {
    let protected = battle
        .state
        .pokemon(target)
        .volatiles()
        .get::<Protect>()
        .is_some();
    if !protected || !usable.data.flags.contains(&MoveFlag::Protect) {
        return Ok(false);
    }
    // Champions' Unseen Fist lets a contact move through Protect, at reduced damage.
    if battle.state.pokemon(user).ability() == AbilityId::new("unseenfist").expect("an ability")
        && usable.data.flags.contains(&MoveFlag::Contact)
    {
        return Err(StepError::Unported(Cow::Borrowed(
            "ability: Unseen Fist through Protect, as Champions has it",
        )));
    }
    let protect = Effect::Move(MoveId::new("protect").expect("a move"));
    battle.trace_handler(protect, Holding::Pokemon(target), Handler::TryHit);
    let args = vec![
        Arg::Pokemon(battle.pokemon_ref(target)),
        Arg::Effect(protect),
    ];
    battle.add(LineKind::Activate, args);
    Ok(true)
}

/// Showdown's `hitStepBreakProtect`, for a move such as Feint: it ends its targets'
/// Protect and their Protect counter, saying `-activate|p2a: Snorlax|move: Feint`, or
/// `move: <name>|[broken]` for another such move. The other moves and side conditions it
/// would end aren't ported, so a target with one would stop the battle.
fn break_protection(
    battle: &mut Battle<'_>,
    usable: &Usable,
    targets: &[PokemonId],
) -> Result<(), StepError> {
    const OWN: [&str; 6] = [
        "banefulbunker",
        "burningbulwark",
        "kingsshield",
        "obstruct",
        "silktrap",
        "spikyshield",
    ];
    const SIDE: [&str; 4] = ["craftyshield", "matblock", "quickguard", "wideguard"];
    for &target in targets {
        let volatiles = battle.state.pokemon(target).volatiles();
        let side = battle.state.side(target.side);
        if OWN.iter().any(|id| volatiles.contains(id))
            || SIDE.iter().any(|id| side.conditions().contains(id))
        {
            return Err(StepError::Unported(Cow::Borrowed("breaking protection")));
        }
        if volatiles.get::<Protect>().is_none() {
            continue;
        }
        battle.remove_condition(At::Volatile(target, "protect"));
        let mut args = vec![
            Arg::Pokemon(battle.pokemon_ref(target)),
            Arg::Effect(Effect::Move(usable.id)),
        ];
        if usable.id.as_str() != "feint" {
            args.push(Arg::Tag(Tag::Broken, None));
        }
        battle.add(LineKind::Activate, args);
        battle.remove_condition(At::Volatile(target, "stall"));
    }
    Ok(())
}

/// A move's chance to hit out of 100, or `None` if it can't miss, as Showdown's
/// `hitStepAccuracy`. Effects change it first, such as the user's Wide Lens and the
/// target's Bright Powder (`ModifyAccuracy`), then its user's accuracy and its target's
/// evasion change it by stage, which Keen Eye's holder ignores. A one-hit knockout move
/// ignores them: it hits 30 times in 100, or Sheer Cold 20 for a user that isn't an Ice
/// type. No Guard still makes any move hit, and so does Toxic used by a Poison type,
/// once the effects have had their say.
fn accuracy(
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

/// Whether Showdown's `TryHit` event, run on its own, stops a move at a target, having
/// said why: Psychic Terrain, then Protect, then the target's effects, as in the steps
/// above. Perish Song runs it for each Pokémon on the field (`moves/perishsong.rs`).
pub(crate) fn try_hit_stops(
    battle: &mut Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    target: PokemonId,
) -> Result<bool, StepError> {
    Ok(psychic_terrain_stops(battle, usable, user, target)
        || protect_stops(battle, usable, user, target)?
        || !try_hit_effects(battle, usable, user, target)?)
}

/// Whether the target's effects let a move go on to hit it: Showdown's `onTryHit` on
/// the target, by priority.
fn try_hit_effects(
    battle: &mut Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    target: PokemonId,
) -> Result<bool, StepError> {
    for (effect, hooks) in effects::of(battle, target) {
        if let Some(try_hit) = hooks.try_hit {
            battle.trace_handler(effect, Holding::Pokemon(target), Handler::TryHit);
            if !try_hit(battle, target, usable, user)? {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

/// What the target's and the user's effects and Gravity make of a move's accuracy
/// together, as Showdown's `ModifyAccuracy` event.
pub(crate) fn modified(
    battle: &Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    target: PokemonId,
) -> Result<Modifier, StepError> {
    let gathered = effects::gather(battle, &[target, user], |holder, hooks| {
        let hook = if holder == target {
            hooks.modify_accuracy
        } else {
            hooks.source_modify_accuracy
        };
        hook.map(|hook| (hook.priority, hook.run))
    });
    let gathered = effects::sort_gathered(battle, gathered, "effects that change accuracy")?;
    let by_effects = gathered
        .into_iter()
        .filter_map(|handler| {
            (handler.hook)(battle, handler.holder, usable).map(|m| (handler.priority, m))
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
