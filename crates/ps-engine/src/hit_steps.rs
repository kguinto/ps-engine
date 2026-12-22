//! The steps that decide whether a move reaches each of its targets: Showdown's
//! `hitStepTryHitEvent`, `hitStepTypeImmunity` and `hitStepAccuracy`, in that order.
//!
//! Each step goes through every target before the next starts, so a spread move's
//! `-immune` lines all come before its accuracy rolls. A move's own check that it can
//! hit (Helping Hand's) comes first, with Psychic Terrain's. Then the target's types
//! can make it immune, then Prankster's move can't affect a Dark type (not ported), and
//! then accuracy is rolled for each target, unless the move
//! can't miss. A miss is written as `-miss`; a move aimed at one Pokémon also gets
//! `[miss]` on its `move` line.

use std::borrow::Cow;

use ps_data::{Accuracy, MoveCategory};

use crate::battle::Battle;
use crate::grounded::Grounded;
use crate::moves::{self, Usable};
use crate::type_chart;
use crate::{
    AbilityId, Arg, BoostStat, ConditionId, Effect, LineKind, MoveId, MoveTarget, PokemonId,
    RollId, StepError, Tag, TypeName,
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
    if let Some(try_hit) = usable.hooks.and_then(|hooks| hooks.try_hit)
        && !targets.iter().any(|&target| try_hit(battle, user, target))
    {
        battle.add(LineKind::Fail, vec![Arg::Pokemon(battle.pokemon_ref(user))]);
        battle.attr_last_move(Tag::Still, None);
        return Ok(Vec::new());
    }
    // Psychic Terrain stops a move with raised priority aimed at a foe, unless the foe
    // isn't grounded, which isn't ported.
    let psychic = MoveId::new("psychicterrain").expect("a move");
    if battle.state.terrain().is_some_and(|t| t.id == psychic)
        && moves::priority(&battle.state, user, usable.data) > 0
        && targets.iter().any(|target| user.side != target.side)
    {
        return Err(StepError::Unported(Cow::Borrowed(
            "Psychic Terrain stopping a move",
        )));
    }
    let mut left = Vec::new();
    for &target in targets {
        if immunity(battle, usable, target) {
            left.push(target);
        }
    }
    // A move made faster by Prankster doesn't affect a Dark-type foe.
    let prankster = AbilityId::new("prankster").expect("an ability");
    if battle.state.pokemon(user).ability() == prankster
        && left.iter().any(|target| {
            user.side != target.side
                && battle
                    .state
                    .pokemon(*target)
                    .types()
                    .contains(&TypeName::Dark)
        })
    {
        return Err(StepError::Unported(Cow::Borrowed(
            "Prankster's move at a Dark type",
        )));
    }
    let mut reached = Vec::new();
    for target in left {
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
    Ok(reached)
}

/// Whether the target's types let the move affect it, as Showdown's `runImmunity`, and
/// says so if not. Status moves ignore types unless their data says otherwise. A Ground
/// move affects only Pokémon on the ground.
fn immunity(battle: &mut Battle<'_>, usable: &Usable, target: PokemonId) -> bool {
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
        if !type_chart::immune(battle.patch, data.r#type, types) {
            return true;
        }
    }
    battle.add(LineKind::Immune, args);
    false
}

/// A move's chance to hit out of 100, or `None` if it can't miss, as Showdown's
/// `hitStepAccuracy`. Its user's accuracy and its target's evasion change it by stage.
fn accuracy(
    battle: &Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    target: PokemonId,
) -> Result<Option<u32>, StepError> {
    let Accuracy::Percent(accuracy) = usable.data.accuracy else {
        return Ok(None);
    };
    if usable.data.target == MoveTarget::Self_ {
        return Ok(None);
    }
    let has = |id: PokemonId, ability: &str| {
        battle.state.pokemon(id).ability() == AbilityId::new(ability).expect("an ability")
    };
    let sandstorm = ConditionId::new("sandstorm").expect("a condition");
    if has(target, "sandveil") && battle.state.weather().is_some_and(|w| w.id == sandstorm) {
        return Err(StepError::Unported(Cow::Borrowed(
            "ability: Sand Veil's evasion in a sandstorm",
        )));
    }
    // No Guard makes moves by or at its holder always hit.
    if has(user, "noguard") || has(target, "noguard") {
        return Ok(None);
    }
    let mut accuracy = u32::from(accuracy);
    let mut net = i32::from(battle.state.pokemon(user).boosts().get(BoostStat::Accuracy));
    if usable.data.ignore_evasion != Some(true) {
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
