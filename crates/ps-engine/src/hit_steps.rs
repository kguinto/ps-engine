//! The steps that decide whether a move reaches each of its targets: Showdown's
//! `hitStepTryHitEvent`, `hitStepTypeImmunity`, `hitStepAccuracy` and
//! `hitStepBreakProtect`, in that order.
//!
//! Each step goes through every target before the next starts, so a spread move's
//! `-immune` lines all come before its accuracy rolls. A move's own check that it can
//! hit (Helping Hand's) comes first, then Psychic Terrain's, then the targets' effects'
//! (Sturdy's, Volt Absorb's), by Showdown's priorities for `onTryHit`. Then the
//! target's types can make it immune, then a Dark type is immune to a move made faster
//! by Prankster, and then accuracy is rolled for each target, unless the move can't
//! miss. A move's own code can change its accuracy first, as Thunder's does in rain and
//! sun, then effects change it, such as Compound Eyes, Wide Lens and Bright Powder,
//! then stat stages, which Keen Eye's holder's moves ignore for evasion. A one-hit
//! knockout move's own immunity comes just before its accuracy. A miss is written as
//! `-miss`; a move aimed at one Pokémon also gets `[miss]` on its `move` line. Last, a
//! move such as Feint would end its targets' protection, which nothing ported starts.

use std::borrow::Cow;

use ps_data::{Accuracy, MoveCategory, Ohko};

use crate::Handler;
use crate::battle::Battle;
use crate::conditions::Terrain;
use crate::effects;
use crate::grounded::Grounded;
use crate::modifier::Modifier;
use crate::moves::{self, Usable};
use crate::trace::Holding;
use crate::type_chart;
use crate::{
    AbilityId, Arg, BoostStat, Effect, LineKind, MoveTarget, PokemonId, RollId, StepError, Tag,
    TypeName,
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
    let try_hit = usable.hooks.and_then(|hooks| hooks.try_hit);
    if try_hit.is_some() {
        let effect = Effect::Move(usable.id);
        battle.trace_handler(effect, Holding::Pokemon(user), Handler::TryHit);
    }
    if let Some(try_hit) = try_hit
        && !targets.iter().any(|&target| try_hit(battle, user, target))
    {
        battle.add(LineKind::Fail, vec![Arg::Pokemon(battle.pokemon_ref(user))]);
        battle.attr_last_move(Tag::Still, None);
        return Ok(Vec::new());
    }
    // Psychic Terrain stops a move (its `onTryHit` at priority 4, before the targets'
    // effects' at 0) with raised priority aimed at a foe, unless the
    // foe isn't grounded, which isn't ported.
    if battle.state.field().terrain_is(Terrain::PsychicTerrain)
        && moves::priority(&battle.state, user, usable.data) > 0
        && targets.iter().any(|target| user.side != target.side)
    {
        return Err(StepError::Unported(Cow::Borrowed(
            "Psychic Terrain stopping a move",
        )));
    }
    // The targets' effects can stop the move too, each saying why, as Sturdy does for a
    // one-hit knockout move.
    let mut tried = Vec::new();
    for &target in targets {
        if try_hit_effects(battle, usable, user, target)? {
            tried.push(target);
        }
    }
    let targets = &tried[..];
    let mut left = Vec::new();
    for &target in targets {
        if immunity(battle, usable, user, target) {
            left.push(target);
        }
    }
    let mut affected = Vec::new();
    for target in left {
        if prankster_affects(battle, usable, user, target) {
            affected.push(target);
        }
    }
    let mut reached = Vec::new();
    for target in affected {
        if !ohko_affects(battle, usable, target) {
            continue;
        }
        let Some(accuracy) = accuracy(battle, usable, user, target)? else {
            reached.push(target);
            continue;
        };
        let id = name(battle, target);
        if battle.dice.chance(id, accuracy, 100)? {
            reached.push(target);
            continue;
        }
        if !spread {
            battle.attr_last_move(Tag::Miss, None);
        }
        let args = vec![
            Arg::Pokemon(battle.pokemon_ref(user)),
            Arg::Pokemon(battle.pokemon_ref(target)),
        ];
        battle.add(LineKind::Miss, args);
    }
    if usable.data.breaks_protect == Some(true) {
        break_protection(battle, &reached)?;
    }
    Ok(reached)
}

/// Showdown's `hitStepBreakProtect`, for a move such as Feint: it ends its targets'
/// protection. None of the moves that protect are ported, so there's none to end, and
/// if there were, the battle would stop.
fn break_protection(battle: &Battle<'_>, targets: &[PokemonId]) -> Result<(), StepError> {
    const OWN: [&str; 7] = [
        "banefulbunker",
        "burningbulwark",
        "kingsshield",
        "obstruct",
        "protect",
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
    }
    Ok(())
}

/// Whether the target's types let the move affect it, as Showdown's `runImmunity`, and
/// says so if not. Status moves ignore types unless their data says otherwise, and
/// Scrappy's holder's Normal and Fighting moves ignore them. A Ground move affects only
/// Pokémon on the ground.
fn immunity(battle: &mut Battle<'_>, usable: &Usable, user: PokemonId, target: PokemonId) -> bool {
    let data = usable.data;
    if data
        .ignore_immunity
        .unwrap_or(data.category == MoveCategory::Status)
    {
        return true;
    }
    let mut args = vec![Arg::Pokemon(battle.pokemon_ref(target))];
    if data.r#type == TypeName::Ground {
        match battle.grounded(target) {
            Grounded::Yes => return true,
            Grounded::Flying => {}
            Grounded::Levitate => {
                let levitate = AbilityId::new("levitate").expect("an ability");
                let from = Arg::Effect(Effect::Ability(levitate));
                args.push(Arg::Tag(Tag::From, Some(Box::new(from))));
            }
        }
    } else {
        let types = battle.state.pokemon(target).types();
        // Scrappy makes its holder's Normal and Fighting moves ignore immunity.
        let scrappy = AbilityId::new("scrappy").expect("an ability");
        let ignored = battle.state.pokemon(user).ability() == scrappy
            && matches!(data.r#type, TypeName::Normal | TypeName::Fighting);
        if ignored || !type_chart::immune(battle.patch, data.r#type, types) {
            return true;
        }
    }
    battle.add(LineKind::Immune, args);
    false
}

/// Whether a move made faster by Prankster can affect its target, and says so if not:
/// a Dark-type foe is immune, as Showdown's `hitStepTryImmunity`. Showdown adds a hint
/// first, unless the move's status is one the target's types couldn't have anyway.
fn prankster_affects(
    battle: &mut Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    target: PokemonId,
) -> bool {
    let prankster = AbilityId::new("prankster").expect("an ability");
    let boosted = usable.data.category == MoveCategory::Status
        && battle.state.pokemon(user).ability() == prankster;
    let types = battle.state.pokemon(target).types();
    if !boosted || user.side == target.side || !type_chart::immune_to_prankster(types) {
        return true;
    }
    let immune_anyway = usable
        .data
        .status
        .is_some_and(|status| type_chart::immune_to_status(status, types));
    if !immune_anyway {
        let hint = "Since gen 7, Dark is immune to Prankster moves.";
        battle.add(LineKind::Hint, vec![Arg::Text(hint.into())]);
    }
    battle.add(
        LineKind::Immune,
        vec![Arg::Pokemon(battle.pokemon_ref(target))],
    );
    false
}

/// Whether a one-hit knockout move can affect its target, and says so if not, as the
/// start of Showdown's `hitStepAccuracy`: Sheer Cold doesn't affect Ice types. Showdown
/// also makes a target of a higher level immune, which can't happen at Champions' level
/// 50.
fn ohko_affects(battle: &mut Battle<'_>, usable: &Usable, target: PokemonId) -> bool {
    if usable.data.ohko != Some(Ohko::Ice)
        || !battle
            .state
            .pokemon(target)
            .types()
            .contains(&TypeName::Ice)
    {
        return true;
    }
    let args = vec![
        Arg::Pokemon(battle.pokemon_ref(target)),
        Arg::Tag(Tag::Ohko, None),
    ];
    battle.add(LineKind::Immune, args);
    false
}

/// A move's chance to hit out of 100, or `None` if it can't miss, as Showdown's
/// `hitStepAccuracy`. Effects change it first, such as the user's Wide Lens and the
/// target's Bright Powder (`ModifyAccuracy`), then its user's accuracy and its target's
/// evasion change it by stage, which Keen Eye's holder ignores. A one-hit knockout move ignores them: it hits 30 times in
/// 100, or Sheer Cold 20 for a user that isn't an Ice type. No Guard still makes any
/// move hit.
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

/// What the target's and the user's effects make of a move's accuracy together, as
/// Showdown's `ModifyAccuracy` event.
fn modified(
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
    Ok(gathered
        .into_iter()
        .filter_map(|handler| (handler.hook)(battle, handler.holder, usable))
        .fold(Modifier::ONE, Modifier::chain))
}

/// Whether a move that checks its accuracy for each hit, as Triple Axel does, hits its
/// target again, at hit 2 or later, as Showdown's `hitStepMoveHitLoop`. The user's
/// accuracy and the target's evasion change it apart, by stage, with no rounding: the
/// roll succeeds when it's below the exact result, which is the same as below the result
/// rounded up, for the accuracy such moves have. No Guard still makes it hit. `name`
/// names the roll.
///
/// # Errors
///
/// If the roll can't be made, the move's accuracy isn't 90, or an effect such as Wide
/// Lens would change it.
pub(crate) fn hits_again(
    battle: &mut Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    target: PokemonId,
    name: RollId,
) -> Result<bool, StepError> {
    let Accuracy::Percent(accuracy) = usable.data.accuracy else {
        return Ok(true);
    };
    // Showdown's floating point gives the exact result rounded up only for some
    // accuracies, such as 90, every such move's; not for 85 (`tests` below).
    if accuracy != 90 {
        return Err(StepError::Unported(Cow::Borrowed(
            "an accuracy checked for each hit, other than 90",
        )));
    }
    let noguard = AbilityId::new("noguard").expect("an ability");
    let has_noguard = |id: PokemonId| battle.state.pokemon(id).ability() == noguard;
    if has_noguard(user) || has_noguard(target) {
        return Ok(true);
    }
    // Showdown multiplies effects such as Wide Lens into its floating-point accuracy for
    // a later hit, which the engine doesn't do.
    if modified(battle, usable, user, target)? != Modifier::ONE {
        return Err(StepError::Unported(Cow::Borrowed(
            "an effect changing the accuracy of a later hit",
        )));
    }
    let (numerator, denominator) = staged_accuracy(
        u32::from(accuracy),
        battle.state.pokemon(user).boosts().get(BoostStat::Accuracy),
        battle
            .state
            .pokemon(target)
            .boosts()
            .get(BoostStat::Evasion),
    );
    battle
        .dice
        .chance(name, numerator.div_ceil(denominator), 100)
}

/// An accuracy changed by the user's accuracy stage and then the target's evasion stage,
/// each from -6 to 6, as a fraction: Showdown multiplies and divides by `(3 + n) / 3`.
fn staged_accuracy(accuracy: u32, accuracy_stage: i8, evasion_stage: i8) -> (u32, u32) {
    let by = |stage: i8| (3 + u32::from(stage.unsigned_abs().min(6)), 3);
    let (mut numerator, mut denominator) = (accuracy, 1);
    let (up, down) = by(accuracy_stage);
    if accuracy_stage > 0 {
        numerator *= up;
        denominator *= down;
    } else {
        numerator *= down;
        denominator *= up;
    }
    let (up, down) = by(evasion_stage);
    if evasion_stage > 0 {
        numerator *= down;
        denominator *= up;
    } else {
        numerator *= up;
        denominator *= down;
    }
    (numerator, denominator)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Showdown works it out in floating point, which the engine doesn't use. Rounded up,
    /// the two agree wherever it matters, below 100, for an accuracy of 90, which is every
    /// move's that checks it for each hit. They don't for 85: 85 × 5/3 ÷ 5/3 comes to
    /// just over 85. Showdown's multipliers are `[1, 4/3, 5/3, 2, 7/3, 8/3, 3]`.
    #[test]
    #[allow(
        clippy::float_arithmetic,
        reason = "checking against Showdown's arithmetic"
    )]
    fn staged_accuracy_rounds_up_as_showdowns_floats_do_below_100() {
        let table = [1.0, 4.0 / 3.0, 5.0 / 3.0, 2.0, 7.0 / 3.0, 8.0 / 3.0, 3.0];
        for accuracy in [90_u32] {
            for a in -6_i8..=6 {
                for e in -6_i8..=6 {
                    let mut showdown = f64::from(accuracy);
                    let at = |stage: i8| table[usize::from(stage.unsigned_abs())];
                    if a > 0 {
                        showdown *= at(a);
                    } else {
                        showdown /= at(a);
                    }
                    if e > 0 {
                        showdown /= at(e);
                    } else if e < 0 {
                        showdown *= at(e);
                    }
                    let (numerator, denominator) = staged_accuracy(accuracy, a, e);
                    let ours = numerator.div_ceil(denominator);
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    let theirs = showdown.ceil() as u32;
                    if ours < 100 || theirs < 100 {
                        assert_eq!(ours, theirs, "{accuracy} at {a}, {e}");
                    }
                }
            }
        }
    }
}
