//! The attacking and defending stats of a hit: each at its stage, then what effects make
//! of it, as Showdown's `getDamage` works them out before the base damage.
//!
//! The attacking stat is the user's, or the target's for Foul Play, at its stage, which a
//! critical hit raises to 0 if it's lowered. Hustle then changes it straight away, and
//! the user's effects (`onModifyAtk`, `onModifySpA`, with Flash Fire's condition on the
//! user) and the target's (`onSourceModifyAtk`, such as Thick Fat) chain their
//! multipliers, applied once. The defending stat is the target's at its stage, which a
//! critical hit or a move that ignores stages lowers to 0 if it's raised; the weather
//! then raises it, rounded straight away, and the target's effects chain theirs.
//! Effects that change the same stat go by priority, then their holders' recorded
//! speed, then conditions, abilities and items. `damage.rs` uses these, and the trace
//! shows them as the `attack-stat`, `attack`, `defense-stat` and `defense` steps.
//!
//! A physical move uses Attack against Defense and a special one Special Attack against
//! Special Defense, unless its data names others, as Body Press's attacks with Defense
//! and Psyshock's hits Defense. Wonder Room swaps Defense and Special Defense
//! (`moves/wonderroom.rs`) in two places, as Showdown does:
//!
//! - every Pokémon's values of the two, though not their stages, as Showdown's
//!   `calculateStat` does, which confusion's hit on its holder uses too;
//! - a move that attacks with a defending stat attacks with the other, stages and all,
//!   as Showdown's `getDamage` does.
//!
//! So Body Press, under Wonder Room, attacks with Special Defense's stage and, by the
//! first swap, Defense's value again. That's intended: it's what Showdown does.

use ps_data::{MoveCategory, OverrideOffensivePokemon, StatIdExceptHp};

use super::Hit;
use super::steps::{Step, Steps, changed};
use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::conditions::FlashFire;
use crate::effects::{self, ModifyStat};
use crate::moves::wonderroom;
use crate::speed::staged;
use crate::{AbilityId, BoostStat, ConditionId, Effect, PokemonId, TypeName};

/// The stat a hit attacks with, by its data, before Wonder Room.
fn listed_attacking(hit: &Hit<'_>) -> StatIdExceptHp {
    let data = hit.usable.data;
    data.override_offensive_stat
        .unwrap_or(if data.category == MoveCategory::Physical {
            StatIdExceptHp::Atk
        } else {
            StatIdExceptHp::Spa
        })
}

/// The stat a hit attacks with. Under Wonder Room, a move that attacks with a defending
/// stat attacks with the other.
fn attacking(battle: &Battle<'_>, hit: &Hit<'_>) -> StatIdExceptHp {
    let stat = listed_attacking(hit);
    if hit.usable.data.override_offensive_stat.is_some() && wonderroom::on(battle) {
        wonderroom::swapped(stat)
    } else {
        stat
    }
}

/// The stat a hit's target defends with.
fn defending(hit: &Hit<'_>) -> StatIdExceptHp {
    let data = hit.usable.data;
    data.override_defensive_stat
        .unwrap_or(if data.category == MoveCategory::Physical {
            StatIdExceptHp::Def
        } else {
            StatIdExceptHp::Spd
        })
}

/// A Pokémon's stat at a stage, as Showdown's `calculateStat`, which confusion's hit on
/// its holder uses too. Wonder Room swaps the defending stats' values, though not their
/// stages.
pub(crate) fn stat_at(battle: &Battle<'_>, id: PokemonId, stat: StatIdExceptHp, stage: i8) -> u32 {
    let table = battle.state.pokemon(id).stats();
    let stat = if wonderroom::on(battle) {
        wonderroom::swapped(stat)
    } else {
        stat
    };
    let value = match stat {
        StatIdExceptHp::Atk => table.atk,
        StatIdExceptHp::Def => table.def,
        StatIdExceptHp::Spa => table.spa,
        StatIdExceptHp::Spd => table.spd,
        StatIdExceptHp::Spe => table.spe,
    };
    let staged = staged(i32::from(value), i32::from(stage));
    u32::try_from(staged).expect("stats aren't negative")
}

/// The stage that goes with a stat.
const fn boost_stat(stat: StatIdExceptHp) -> BoostStat {
    match stat {
        StatIdExceptHp::Atk => BoostStat::Atk,
        StatIdExceptHp::Def => BoostStat::Def,
        StatIdExceptHp::Spa => BoostStat::Spa,
        StatIdExceptHp::Spd => BoostStat::Spd,
        StatIdExceptHp::Spe => BoostStat::Spe,
    }
}

/// The attacking stat. Foul Play uses its target's. A critical hit ignores a lowered
/// stage. Then the user's effects change it, by the stat used, with Flash Fire's condition
/// on the user for a Fire move, and the target's, such as Thick Fat.
pub(super) fn attack_stat(
    battle: &Battle<'_>,
    hit: &Hit<'_>,
    crit: bool,
    steps: &mut Steps,
) -> u32 {
    let data = hit.usable.data;
    let attacker = match data.override_offensive_pokemon {
        Some(OverrideOffensivePokemon::Target) => hit.target,
        _ => hit.user,
    };
    let stat = attacking(battle, hit);
    let mut stage = battle
        .state
        .pokemon(attacker)
        .boosts()
        .get(boost_stat(stat));
    if crit && stage < 0 {
        stage = 0;
    }
    let value = stat_at(battle, attacker, stat, stage);
    if steps.kept() {
        let raw = stat_at(battle, attacker, stat, 0);
        steps.push(Step::new("attack-stat", Some(raw), value).at_stage(stage));
    }
    // Showdown asks the user's effects, whoever's stat it is, as `ModifyAtk` or
    // `ModifySpA` by the move's category, even for Body Press, which attacks with
    // Defense: `getDamage` sets the stat back to Attack or Special Attack before the
    // event. So nothing that changes Defense, such as snow, applies to it. The target's
    // effects can change it too, as Thick Fat does.
    let asked: [Asked; 2] = if data.category == MoveCategory::Physical {
        [
            (hit.user, |hooks| hooks.modify_atk),
            (hit.target, |hooks| hooks.source_modify_atk),
        ]
    } else {
        [
            (hit.user, |hooks| hooks.modify_spa),
            (hit.target, |hooks| hooks.source_modify_spa),
        ]
    };
    // Hustle changes the stat itself rather than chaining a multiplier with the others,
    // as Showdown's `onModifyAtk` for it returns `this.modify(atk, 1.5)`, so it's applied
    // first, whatever its priority.
    let hustle = AbilityId::new("hustle").expect("an ability");
    let hustled = data.category == MoveCategory::Physical
        && battle.state.pokemon(hit.user).ability() == hustle;
    let before = if hustled {
        Modifier::ONE_AND_A_HALF.apply(value)
    } else {
        value
    };
    // Flash Fire's condition on the user raises the stat for a Fire move.
    let conditions: Vec<_> = battle
        .state
        .pokemon(hit.user)
        .volatiles()
        .get::<FlashFire>()
        .map(|_| {
            let effect = Effect::Ability(AbilityId::new("flashfire").expect("an ability"));
            (hit.user, effect, FLASH_FIRE)
        })
        .into_iter()
        .collect();
    let (modifier, mut effects) = modifier(battle, hit, &asked, &conditions);
    let attack = modifier.apply(before);
    if hustled {
        effects.insert(0, Effect::Ability(hustle));
    }
    steps.push(changed("attack", value, attack, modifier, effects));
    attack
}

/// A Pokémon whose effects are asked to change a stat, and which of their hooks.
type Asked = (
    PokemonId,
    fn(&effects::Hooks) -> Option<effects::ModifyStat>,
);

/// Flash Fire's condition: half again to a Fire move's attacking stat, at priority 5.
const FLASH_FIRE: ModifyStat = ModifyStat {
    priority: 5,
    run: |_, _, hit| (hit.kind() == Some(TypeName::Fire)).then_some(Modifier::ONE_AND_A_HALF),
};

/// What Pokémon's effects that change a stat make of it together, and the effects that
/// changed it, with any of their conditions that change it too. They go in order of
/// priority, then by their holders' recorded speed, then conditions, abilities and items.
fn modifier(
    battle: &Battle<'_>,
    hit: &Hit<'_>,
    asked: &[Asked],
    conditions: &[(PokemonId, Effect, ModifyStat)],
) -> (Modifier, Vec<Effect>) {
    let mut hooks = Vec::new();
    // A holder's conditions go before its ability and item at the same priority and
    // speed (Showdown's sub-order 2 for a condition), so they're gathered first.
    for &(holder, effect, hook) in conditions {
        let speed = battle.state.pokemon(holder).recorded_speed();
        hooks.push((hook.priority, speed, holder, effect, hook));
    }
    for &(holder, which) in asked {
        let speed = battle.state.pokemon(holder).recorded_speed();
        for (effect, hooks_of) in effects::of(battle, holder) {
            if let Some(hook) = which(&hooks_of) {
                hooks.push((hook.priority, speed, holder, effect, hook));
            }
        }
    }
    // Stable, so an ability stays before its holder's item.
    hooks.sort_by_key(|&(priority, speed, ..)| (-priority, -speed));
    let mut modifier = Modifier::ONE;
    let mut changed = Vec::new();
    for (_, _, holder, effect, hook) in hooks {
        if let Some(change) = (hook.run)(battle, holder, hit) {
            modifier = modifier.chain(change);
            changed.push(effect);
        }
    }
    (modifier, changed)
}

/// The defending stat. A critical hit ignores a raised stage, and so do moves that
/// ignore the target's stages. Then the weather can change it: a sandstorm raises a
/// Rock type's Special Defense, and snow an Ice type's Defense, each rounded straight
/// away. Last, the target's effects change the stat, such as Marvel Scale's Defense or
/// Assault Vest's Special Defense.
pub(super) fn defense_stat(
    battle: &Battle<'_>,
    hit: &Hit<'_>,
    crit: bool,
    steps: &mut Steps,
) -> u32 {
    let stat = defending(hit);
    let target = battle.state.pokemon(hit.target);
    let mut stage = target.boosts().get(boost_stat(stat));
    if hit.usable.data.ignore_defensive == Some(true) || (crit && stage > 0) {
        stage = 0;
    }
    let value = stat_at(battle, hit.target, stat, stage);
    if steps.kept() {
        let raw = stat_at(battle, hit.target, stat, 0);
        steps.push(Step::new("defense-stat", Some(raw), value).at_stage(stage));
    }
    let weather = battle
        .state
        .field()
        .weather()
        .map(|w| w.condition().condition());
    let raised = |condition: &str, kind, which| {
        weather == ConditionId::new(condition) && target.types().contains(&kind) && stat == which
    };
    let mut effects = Vec::new();
    let mut by = Vec::new();
    let mut defense = value;
    if let Some(id) = weather
        && (raised("sandstorm", TypeName::Rock, StatIdExceptHp::Spd)
            || raised("snowscape", TypeName::Ice, StatIdExceptHp::Def))
    {
        defense = Modifier::ONE_AND_A_HALF.apply(defense);
        effects.push(Effect::Condition(id));
        by.push(Modifier::ONE_AND_A_HALF);
    }
    let asked: Option<[Asked; 1]> = match stat {
        StatIdExceptHp::Def => Some([(hit.target, |hooks| hooks.modify_defense)]),
        StatIdExceptHp::Spd => Some([(hit.target, |hooks| hooks.modify_special_defense)]),
        _ => None,
    };
    if let Some(asked) = asked {
        let (modifier, changed) = modifier(battle, hit, &asked, &[]);
        defense = modifier.apply(defense);
        if !changed.is_empty() {
            effects.extend(changed);
            by.push(modifier);
        }
    }
    // Each is rounded on its own, so one multiplier says it only if one source changed it.
    let step = Step::new("defense", Some(value), defense).with(effects);
    steps.push(match by[..] {
        [only] => step.by(only),
        _ => step,
    });
    defense
}
