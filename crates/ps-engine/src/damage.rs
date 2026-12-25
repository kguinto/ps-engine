//! How much damage one hit of an attack does to one target: Showdown's `getDamage` and
//! Champions' `modifyDamage`.
//!
//! First the critical hit is rolled, then the move's power (`damage/base_power.rs`),
//! the attacker's attacking stat and the target's defending stat are worked out, each
//! with its stage and then what effects make of it (`damage/stats.rs`). They give the
//! base damage, which goes through Champions' steps in order: two is added, then the
//! spread modifier (or Parental Bond's, for its second hit), the weather, a critical
//! hit, the damage roll, the same-type bonus, type effectiveness, a burn, and the final
//! modifiers, such as Life Orb's and Solid Rock's (`damage/final_modifiers.rs`). Damage
//! of 0 becomes 1, and it's cut to 16 bits. A one-hit knockout move skips all of that
//! and takes its target's maximum HP, and a move that works out its damage its own way,
//! as Super Fang does, skips it too.
//!
//! Every step is in whole numbers with Showdown's rounding (`modifier.rs`). Effects that
//! answer the same question chain their multipliers, and the result is applied once.
//! The power, the attacking and defending stats and the final modifiers are each one of
//! Showdown's events, which the event runner runs (`event_runner.rs`): it asks the
//! hook tables of the effects involved (`effects.rs`), the user's, the target's,
//! anyone's on the field, the sides' and the field's, as each event does, and puts
//! them in Showdown's order. Handlers still tied are settled by a roll named after the
//! hit and the event: `power-order`, `attack-order`, `defense-order` and
//! `damage-order` for the final modifiers. The weather's changes to damage and to the
//! defending stat are made here. A battle stops before any other effect with code can
//! be in play, so nothing else has to be asked.
//!
//! Type effectiveness and the critical hit are written to the log here, as Showdown
//! does, before the damage itself.
//!
//! When the step's trace is on, each step is kept with its rounding and the effects that
//! changed it ([`Steps`]), named as the harness names Showdown's, and the calculation goes
//! in the trace once it's done. When it's off, nothing is kept.

use std::borrow::Cow;

use ps_data::{Damage, MoveCategory};

mod base_power;
mod final_modifiers;
pub(crate) mod screens;
mod stats;
mod steps;

use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::conditions::{DragonCheer, Weather};
use crate::effects;
use crate::moves::Usable;
use crate::type_chart;
use crate::{
    AbilityId, Arg, ConditionId, DamageCalculation, Effect, EffectMoment, LineKind, MoveId,
    PokemonId, Question, RollId, StatusId, StepError, TypeName,
};
use base_power::base_power;
use final_modifiers::final_modifier;
pub(crate) use stats::stat_at;
use stats::{attack_stat, defense_stat};
use steps::{Step, Steps, changed};

/// Every Pokémon in Champions is at this level.
pub(crate) const LEVEL: u32 = 50;

/// One hit of an attack on one target.
pub(crate) struct Hit<'a> {
    pub usable: &'a Usable,
    pub user: PokemonId,
    pub target: PokemonId,
    /// Whether the move hits more than one target, which weakens it.
    pub spread: bool,
    /// Whether this is Parental Bond's second hit, which is weaker still.
    pub bond_again: bool,
    /// When its rolls happen, for their names.
    pub moment: EffectMoment,
    /// Which use of the move this is in the turn.
    pub occurrence: u8,
    /// The HP the move's earlier hits took from all their targets: Showdown's
    /// `totalDamage` as this hit lands, which Innards Out adds to its own.
    pub earlier_damage: u32,
    /// Whether it's Dragon Darts hitting each of two targets once: Showdown's
    /// `smartTarget` (`smart_target.rs`).
    pub smart: bool,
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

    /// The move's type, or `None` if it has none, as Struggle.
    pub(crate) const fn kind(&self) -> Option<TypeName> {
        self.usable.kind
    }
}

/// What the damage calculation has found of a hit by the time of its final modifiers.
#[derive(Clone, Copy)]
pub(crate) struct Landed {
    /// Its type effectiveness in steps: 1 for super effective, -1 for resisted.
    pub effectiveness: i8,
    /// Whether it's a critical hit.
    pub crit: bool,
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
    // Damage the move works out its own way comes next, with no rolls.
    if let Some(damage) = hit.usable.attack.and_then(|hooks| hooks.damage) {
        return Ok((damage(battle, hit.user, hit.target), false));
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
    let power = base_power(battle, hit, steps)?;
    if power == 0 {
        return Ok((0, crit));
    }
    let attack = attack_stat(battle, hit, crit, steps)?;
    let defense = defense_stat(battle, hit, crit, steps)?;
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
    // Dragon Cheer's condition adds its own: 2 for a Dragon type when it started, else 1.
    if let Some(cheer) = battle
        .state
        .pokemon(hit.user)
        .volatiles()
        .get::<DragonCheer>()
    {
        ratio += if cheer.dragon { 2 } else { 1 };
        effects.push(Effect::Move(MoveId::new("dragoncheer").expect("a move")));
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

/// The hit's type effectiveness in steps, 1 for super effective and -1 for resisted:
/// Showdown's `typeMod`. Every type takes a typeless move normally, and an Iron Ball can
/// make every type take a Ground move normally.
pub(crate) fn effectiveness(battle: &Battle<'_>, hit: &Hit<'_>) -> i8 {
    let target_types = battle.state.pokemon(hit.target).types();
    hit.kind()
        .filter(|&kind| !effects::makes_neutral(battle, kind, hit.target))
        .map_or(0, |kind| {
            type_chart::effectiveness(battle.patch, kind, target_types).clamp(-6, 6)
        })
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
    } else if hit.bond_again {
        let weakened = Modifier::QUARTER.apply(damage);
        calculation.push(Step::new("spread", Some(damage), weakened).by(Modifier::QUARTER));
        damage = weakened;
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
    if kind.is_some_and(|kind| user.types().contains(&kind)) {
        let stab = Modifier::ONE_AND_A_HALF.apply(damage);
        calculation.push(Step::new("stab", Some(damage), stab).by(Modifier::ONE_AND_A_HALF));
        damage = stab;
    } else {
        calculation.push(Step::new("stab", Some(damage), damage));
    }

    let steps = effectiveness(battle, hit);
    let target = battle.pokemon_arg(hit.target);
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
    let landed = Landed {
        effectiveness: steps,
        crit,
    };
    let (modifier, effects) = final_modifier(battle, hit, landed)?;
    let after_final = modifier.apply(damage);
    calculation.push(changed("final", damage, after_final, modifier, effects));
    damage = after_final;
    if damage == 0 {
        calculation.push(Step::new("minimum", Some(0), 1));
        return Ok(1);
    }
    Ok(damage % (1 << 16))
}

/// The weather's change to damage, by the target's weather, and the weather if it
/// changed it: rain strengthens Water moves and weakens Fire moves, and the sun the other
/// way round.
fn weather(battle: &Battle<'_>, hit: &Hit<'_>) -> (Modifier, Option<ConditionId>) {
    let Some(weather) = battle.state.field().weather().map(|w| *w.condition()) else {
        return (Modifier::ONE, None);
    };
    let (stronger, weaker) = match weather {
        Weather::RainDance => (TypeName::Water, TypeName::Fire),
        Weather::SunnyDay => (TypeName::Fire, TypeName::Water),
        Weather::Sandstorm | Weather::Snowscape => return (Modifier::ONE, None),
    };
    if hit.kind() == Some(stronger) {
        (Modifier::ONE_AND_A_HALF, Some(weather.condition()))
    } else if hit.kind() == Some(weaker) {
        (Modifier::HALF, Some(weather.condition()))
    } else {
        (Modifier::ONE, None)
    }
}

fn unported(what: &'static str) -> StepError {
    StepError::Unported(Cow::Borrowed(what))
}
