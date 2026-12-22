//! How much damage one hit of an attack does to one target: Showdown's `getDamage` and
//! Champions' `modifyDamage`.
//!
//! First the critical hit is rolled, then the move's power, the attacker's attacking stat
//! and the target's defending stat are worked out, each with its stage and then what
//! effects make of it. They give the base damage, which goes through Champions' steps in
//! order: two is added, then the spread modifier, the weather, a critical hit, the
//! damage roll, the same-type bonus, type effectiveness, a burn, and the final
//! modifiers. Damage of 0 becomes 1, and it's cut to 16 bits. A one-hit knockout move
//! skips all of that and takes its target's maximum HP.
//!
//! Every step is in whole numbers with Showdown's rounding (`modifier.rs`). Effects that
//! answer the same question chain their multipliers, and the result is applied once.
//! The effects that can answer here are the field's weather and terrain, Helping Hand, a
//! gem's condition, and the abilities and items ported with a hook for it
//! (`effects.rs`): the critical-hit stage, power, attacking and defending stats, and the
//! final modifiers, such as Life Orb's and a berry's that halves a hit. A battle stops
//! before any other effect with code can be in play, so nothing else has to be asked.
//!
//! Type effectiveness and the critical hit are written to the log here, as Showdown
//! does, before the damage itself.
//!
//! When the step's trace is on, each step is kept with its rounding and the effects that
//! changed it ([`Steps`]), named as the harness names Showdown's, and the calculation goes
//! in the trace once it's done. When it's off, nothing is kept.

use std::borrow::Cow;

use ps_data::{Damage, MoveCategory, OverrideOffensivePokemon, StatIdExceptHp};

mod steps;

use crate::battle::Battle;
use crate::effects;
use crate::grounded::Grounded;
use crate::modifier::Modifier;
use crate::moves::Usable;
use crate::speed::staged;
use crate::type_chart;
use crate::{
    AbilityId, Arg, BoostStat, ConditionId, DamageCalculation, Effect, EffectMoment, LineKind,
    MoveId, PokemonId, Question, RollId, StatusId, StepError, TypeName,
};
use steps::{Step, Steps, changed};

/// Every Pokémon in Champions is at this level.
const LEVEL: u32 = 50;

/// One hit of an attack on one target.
pub(crate) struct Hit<'a> {
    pub usable: &'a Usable,
    pub user: PokemonId,
    pub target: PokemonId,
    /// Whether the move hits more than one target, which weakens it.
    pub spread: bool,
    /// When its rolls happen, for their names.
    pub moment: EffectMoment,
    /// Which use of the move this is in the turn.
    pub occurrence: u8,
}

impl Hit<'_> {
    /// The name of one of this hit's rolls.
    pub(crate) fn roll(&self, battle: &Battle<'_>, question: Question) -> RollId {
        RollId {
            turn: battle.state.turn(),
            moment: crate::Moment::Effect(self.moment),
            occurrence: self.occurrence,
            question,
        }
    }

    /// The move's type.
    pub(crate) fn kind(&self) -> TypeName {
        self.usable.data.r#type
    }
}

/// The damage one hit does, before anything that stops or changes damage being dealt.
///
/// # Errors
///
/// If a roll can't be made, or the hit needs something that isn't ported.
pub(crate) fn damage(battle: &mut Battle<'_>, hit: &Hit<'_>) -> Result<u32, StepError> {
    let mut steps = Steps(battle.tracing().then(Vec::new));
    let (damage, crit) = calculate(battle, hit, &mut steps)?;
    battle.trace_damage(|battle| DamageCalculation {
        user: battle.pokemon_ref(hit.user),
        id: hit.usable.id,
        target: battle.pokemon_ref(hit.target),
        crit,
        damage,
        steps: steps.0.unwrap_or_default(),
    });
    Ok(damage)
}

/// The damage, and whether it was a critical hit.
fn calculate(
    battle: &mut Battle<'_>,
    hit: &Hit<'_>,
    steps: &mut Steps,
) -> Result<(u32, bool), StepError> {
    let data = hit.usable.data;
    // A one-hit knockout move takes all of its target's HP, with no crit or damage roll.
    if data.ohko.is_some() {
        return Ok((
            u32::from(battle.state.pokemon(hit.target).stats().hp),
            false,
        ));
    }
    match data.damage {
        Some(Damage::Level) => return Ok((LEVEL, false)),
        Some(Damage::Fixed(amount)) => return Ok((amount, false)),
        None => {}
    }
    if data.base_power == 0 {
        return Err(unported("an attack with no base power"));
    }

    let crit = crit(battle, hit, steps)?;
    let power = base_power(battle, hit, steps);
    if power == 0 {
        return Ok((0, crit));
    }
    let attack = attack_stat(battle, hit, crit, steps);
    let defense = defense_stat(battle, hit, crit, steps);
    // Showdown: trunc(trunc(trunc(trunc(2 * L / 5 + 2) * P * A) / D) / 50).
    let base = (2 * LEVEL / 5 + 2) * power * attack / defense.max(1) / 50;
    steps.push(Step::new("base-damage", None, base));
    Ok((modify(battle, hit, base, crit, steps)?, crit))
}

/// Whether the hit is a critical hit. The move's stage, 1 unless its data says
/// otherwise, is changed by its user's effects, such as Scope Lens, and goes up to 4.
/// Showdown rolls 1 in 24 at the first stage, 1 in 8 at the second, 1 in 2 at the third
/// and always at the fourth, and rolls at the fourth too. A move that always crits
/// doesn't roll.
fn crit(battle: &mut Battle<'_>, hit: &Hit<'_>, steps: &mut Steps) -> Result<bool, StepError> {
    let base = hit.usable.data.crit_ratio.unwrap_or(1);
    let mut ratio = base;
    let mut effects = Vec::new();
    for (effect, hooks) in effects::of(battle, hit.user) {
        if let Some(modify) = hooks.modify_crit_ratio {
            let next = modify(battle, hit.user, hit, ratio);
            if next != ratio {
                effects.push(effect);
            }
            ratio = next;
        }
    }
    let stage = ratio.min(4);
    steps.push(Step::new("crit-stage", Some(u32::from(base)), u32::from(stage)).with(effects));
    if let Some(will) = hit.usable.data.will_crit {
        return Ok(will);
    }
    let odds = [0, 24, 8, 2, 1][usize::from(stage)];
    if odds == 0 {
        return Ok(false);
    }
    let name = hit.roll(battle, Question::Crit);
    battle.dice.chance(name, 1, odds)
}

/// The move's power, after effects that change it, by priority: the user's item and
/// ability (Charcoal's is 15), a gem's condition (14), Helping Hand (10), then the
/// terrain (6).
fn base_power(battle: &Battle<'_>, hit: &Hit<'_>, steps: &mut Steps) -> u32 {
    let mut changes: Vec<(i8, Modifier, Effect)> = Vec::new();
    for (effect, hooks) in effects::of(battle, hit.user) {
        if let Some(hook) = hooks.base_power
            && let Some(change) = (hook.run)(battle, hit.user, hit)
        {
            changes.push((hook.priority, change, effect));
        }
    }
    let user = battle.state.pokemon(hit.user);
    let has = |id| {
        user.volatiles()
            .contains_key(&crate::EffectName::new(id).expect("an effect"))
    };
    if has("gem") {
        let gem = Effect::Condition(ConditionId::new("gem").expect("a condition"));
        changes.push((14, Modifier::TERRAIN, gem));
    }
    // Showdown multiplies by 1.5 again if Helping Hand is used on the same Pokémon twice
    // in a turn, which takes Instruct or Dancer; neither is ported.
    if has("helpinghand") {
        let helping_hand = Effect::Move(MoveId::new("helpinghand").expect("a move"));
        changes.push((10, Modifier::ONE_AND_A_HALF, helping_hand));
    }
    if let Some(terrain) = battle.state.terrain().map(|t| t.id) {
        let on_ground = |id| battle.grounded(id) == Grounded::Yes;
        let is = |id: &str| terrain == MoveId::new(id).expect("a terrain");
        let boosted = if is("electricterrain") {
            Some(TypeName::Electric)
        } else if is("grassyterrain") {
            Some(TypeName::Grass)
        } else if is("psychicterrain") {
            Some(TypeName::Psychic)
        } else {
            None
        };
        let weakened = ["earthquake", "bulldoze"]
            .iter()
            .any(|id| hit.usable.id == MoveId::new(id).expect("a move"));
        if is("grassyterrain") && weakened && on_ground(hit.target) {
            changes.push((6, Modifier::HALF, Effect::Move(terrain)));
        } else if boosted == Some(hit.kind()) && on_ground(hit.user) {
            changes.push((6, Modifier::TERRAIN, Effect::Move(terrain)));
        }
    }
    // Each comes from a different kind of effect at a different priority, so none tie.
    changes.sort_by_key(|(priority, _, _)| -priority);
    let modifier = changes
        .iter()
        .fold(Modifier::ONE, |modifier, (_, change, _)| {
            modifier.chain(*change)
        });
    let effects = changes.into_iter().map(|(_, _, effect)| effect).collect();
    let base = hit.usable.data.base_power;
    let power = modifier.apply(base).max(1);
    steps.push(changed("base-power", base, power, modifier, effects));
    power
}

/// Which stat a move attacks with and which it hits, before effects.
fn stats(hit: &Hit<'_>) -> (StatIdExceptHp, StatIdExceptHp) {
    let data = hit.usable.data;
    let physical = data.category == MoveCategory::Physical;
    let attack = data.override_offensive_stat.unwrap_or(if physical {
        StatIdExceptHp::Atk
    } else {
        StatIdExceptHp::Spa
    });
    let defense = data.override_defensive_stat.unwrap_or(if physical {
        StatIdExceptHp::Def
    } else {
        StatIdExceptHp::Spd
    });
    (attack, defense)
}

/// A Pokémon's stat at a stage, as Showdown's `calculateStat`.
fn stat_at(battle: &Battle<'_>, id: PokemonId, stat: StatIdExceptHp, stage: i8) -> u32 {
    let table = battle.state.pokemon(id).stats();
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
/// stage. Then the user's effects change it, by the stat used.
fn attack_stat(battle: &Battle<'_>, hit: &Hit<'_>, crit: bool, steps: &mut Steps) -> u32 {
    let data = hit.usable.data;
    let attacker = match data.override_offensive_pokemon {
        Some(OverrideOffensivePokemon::Target) => hit.target,
        _ => hit.user,
    };
    let (stat, _) = stats(hit);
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
    // event. So nothing that changes Defense, such as snow, applies to it.
    let (modifier, effects) = modifier(battle, hit.user, hit, |hooks| hooks.modify_attack);
    let attack = modifier.apply(value);
    steps.push(changed("attack", value, attack, modifier, effects));
    attack
}

/// What a Pokémon's effects that change a stat make of it together, in order of
/// priority, and the effects that changed it.
fn modifier(
    battle: &Battle<'_>,
    holder: PokemonId,
    hit: &Hit<'_>,
    which: fn(&effects::Hooks) -> Option<effects::ModifyStat>,
) -> (Modifier, Vec<Effect>) {
    let mut hooks: Vec<_> = effects::of(battle, holder)
        .into_iter()
        .filter_map(|(effect, hooks)| which(&hooks).map(|hook| (effect, hook)))
        .collect();
    hooks.sort_by_key(|(_, hook)| -hook.priority);
    let mut modifier = Modifier::ONE;
    let mut changed = Vec::new();
    for (effect, hook) in hooks {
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
fn defense_stat(battle: &Battle<'_>, hit: &Hit<'_>, crit: bool, steps: &mut Steps) -> u32 {
    let (_, stat) = stats(hit);
    let target = battle.state.pokemon(hit.target);
    let mut stage = target.boosts().get(boost_stat(stat));
    if hit.usable.data.ignore_defensive == Some(true) || (crit && stage > 0) {
        stage = 0;
    }
    let value = stat_at(battle, hit.target, stat, stage);
    if steps.kept() {
        let raw = stat_at(battle, hit.target, stat, 0);
        steps.push(Step::new("defence-stat", Some(raw), value).at_stage(stage));
    }
    let weather = battle.state.weather().map(|w| w.id);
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
    let which: Option<fn(&effects::Hooks) -> Option<effects::ModifyStat>> = match stat {
        StatIdExceptHp::Def => Some(|hooks| hooks.modify_defense),
        StatIdExceptHp::Spd => Some(|hooks| hooks.modify_special_defense),
        _ => None,
    };
    if let Some(which) = which {
        let (modifier, changed) = modifier(battle, hit.target, hit, which);
        defense = modifier.apply(defense);
        if !changed.is_empty() {
            effects.extend(changed);
            by.push(modifier);
        }
    }
    // Each is rounded on its own, so one multiplier says it only if one source changed it.
    let step = Step::new("defence", Some(value), defense).with(effects);
    steps.push(match by[..] {
        [only] => step.by(only),
        _ => step,
    });
    defense
}

/// Champions' `modifyDamage`: the steps after the base damage, writing what Showdown
/// writes on the way.
fn modify(
    battle: &mut Battle<'_>,
    hit: &Hit<'_>,
    base: u32,
    crit: bool,
    calculation: &mut Steps,
) -> Result<u32, StepError> {
    let kind = hit.kind();
    let mut damage = base + 2;
    calculation.push(Step::new("add-2", Some(base), damage));
    if hit.spread {
        let spread = Modifier::THREE_QUARTERS.apply(damage);
        calculation.push(Step::new("spread", Some(damage), spread).by(Modifier::THREE_QUARTERS));
        damage = spread;
    }
    let (modifier, weather) = self::weather(battle, hit);
    let after = modifier.apply(damage);
    let effects = weather.into_iter().map(Effect::Condition).collect();
    calculation.push(changed("weather", damage, after, modifier, effects));
    damage = after;
    if crit {
        // Not a modifier: rounded down.
        let critical = damage * 3 / 2;
        calculation.push(Step::new("crit", Some(damage), critical));
        damage = critical;
    }
    let name = hit.roll(battle, Question::Damage);
    let percent = battle.dice.damage(name)?;
    let rolled = damage * u32::from(percent) / 100;
    calculation.push(Step::new("random", Some(damage), rolled));
    damage = rolled;

    let user = battle.state.pokemon(hit.user);
    if user.types().contains(&kind) {
        let stab = Modifier::ONE_AND_A_HALF.apply(damage);
        calculation.push(Step::new("stab", Some(damage), stab).by(Modifier::ONE_AND_A_HALF));
        damage = stab;
    } else {
        calculation.push(Step::new("stab", Some(damage), damage));
    }

    let target_types = battle.state.pokemon(hit.target).types().to_vec();
    let steps = type_chart::effectiveness(battle.patch, kind, &target_types).clamp(-6, 6);
    let target = Arg::Pokemon(battle.pokemon_ref(hit.target));
    let before = damage;
    if steps > 0 {
        let args = vec![target.clone(), Arg::Number(i32::from(steps.min(2)))];
        battle.add(LineKind::SuperEffective, args);
        damage <<= steps;
    } else if steps < 0 {
        let args = vec![target.clone(), Arg::Number(i32::from((-steps).min(2)))];
        battle.add(LineKind::Resisted, args);
        damage >>= -steps;
    }
    calculation.push(Step::new("type", Some(before), damage).at_stage(steps));
    if crit {
        battle.add(LineKind::Crit, vec![target]);
    }

    let user = battle.state.pokemon(hit.user);
    let guts = AbilityId::new("guts").expect("an ability");
    if user.status() == Some(StatusId::Brn)
        && hit.usable.data.category == MoveCategory::Physical
        && user.ability() != guts
    {
        let burned = Modifier::HALF.apply(damage);
        calculation.push(Step::new("burn", Some(damage), burned).by(Modifier::HALF));
        damage = burned;
    }
    let (modifier, effects) = final_modifier(battle, hit, steps)?;
    let after_final = modifier.apply(damage);
    calculation.push(changed("final", damage, after_final, modifier, effects));
    damage = after_final;
    if damage == 0 {
        calculation.push(Step::new("minimum", Some(0), 1));
        return Ok(1);
    }
    Ok(damage % (1 << 16))
}

/// The final modifiers to damage, as Showdown's `ModifyDamage` event: the user's effects,
/// such as Life Orb, and the target's, such as a berry that halves a hit, which is eaten
/// as it's asked. `effectiveness` is the hit's type effectiveness in steps.
fn final_modifier(
    battle: &mut Battle<'_>,
    hit: &Hit<'_>,
    effectiveness: i8,
) -> Result<(Modifier, Vec<Effect>), StepError> {
    let gathered = effects::gather(battle, &[hit.user, hit.target], |holder, hooks| {
        let hook = if holder == hit.user {
            hooks.modify_damage
        } else {
            hooks.source_modify_damage
        };
        hook.map(|hook| (hook.priority, hook.run))
    });
    let gathered = effects::sort_gathered(battle, gathered, "effects that change damage")?;
    let mut modifier = Modifier::ONE;
    let mut changed = Vec::new();
    for handler in gathered {
        if !effects::still_has(battle, handler.holder, handler.effect) {
            continue;
        }
        if let Some(change) = (handler.hook)(battle, handler.holder, hit, effectiveness) {
            modifier = modifier.chain(change);
            changed.push(handler.effect);
        }
    }
    Ok((modifier, changed))
}

/// The weather's change to damage, by the target's weather, and the weather if it
/// changed it: rain strengthens Water moves and weakens Fire moves, and the sun the other
/// way round.
fn weather(battle: &Battle<'_>, hit: &Hit<'_>) -> (Modifier, Option<ConditionId>) {
    let Some(weather) = battle.state.weather() else {
        return (Modifier::ONE, None);
    };
    let (stronger, weaker) = match weather.id.as_str() {
        "raindance" => (TypeName::Water, TypeName::Fire),
        "sunnyday" => (TypeName::Fire, TypeName::Water),
        _ => return (Modifier::ONE, None),
    };
    if hit.kind() == stronger {
        (Modifier::ONE_AND_A_HALF, Some(weather.id))
    } else if hit.kind() == weaker {
        (Modifier::HALF, Some(weather.id))
    } else {
        (Modifier::ONE, None)
    }
}

fn unported(what: &'static str) -> StepError {
    StepError::Unported(Cow::Borrowed(what))
}
