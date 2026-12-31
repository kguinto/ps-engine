//! How much damage one hit of an attack does to one target: Showdown's `getDamage` and
//! Champions' `modifyDamage`.
//!
//! First the critical hit is rolled and put to the target's effects (`damage/crit.rs`),
//! then the move's power (`damage/base_power.rs`), the attacker's attacking stat and the
//! target's defending stat are worked out, each with its stage and then what effects
//! make of it (`damage/stats.rs`). They give the base damage, which goes through
//! Champions' steps in order: two is added, then the spread modifier (or Parental Bond's,
//! for its second hit), the weather, a critical hit, the damage roll, the same-type bonus
//! (`damage/stab.rs`), type effectiveness (`damage/effectiveness.rs`), a burn, and the
//! final modifiers, such as Life Orb's and Solid Rock's (`damage/final_modifiers.rs`).
//! Then a hit that got through a protection by its user's ability, as Unseen Fist lets a
//! contact move do in Champions, does a quarter of that, saying so. Damage of 0 becomes
//! 1, and it's cut to 16 bits. A one-hit knockout move skips all of that and takes its
//! target's maximum HP, and a move that works out its damage its own way, as Super Fang
//! does, skips it too.
//!
//! Every step is in whole numbers with Showdown's rounding (`modifier.rs`). Effects that
//! answer the same question chain their multipliers, and the result is applied once.
//! The critical hit, the power, the attacking and defending stats, the same-type bonus,
//! type effectiveness and the final modifiers are each one of Showdown's events, which
//! the event runner runs (`event_runner.rs`): it asks the hook tables of the effects
//! involved (`effects.rs`), the user's, the target's, anyone's on the field, the sides'
//! and the field's, as each event does, and puts them in Showdown's order. Handlers still
//! tied are settled by a roll named after the hit and the event: `power-order`,
//! `attack-order`, `defense-order` and `damage-order` for the final modifiers. The
//! weather's changes to damage and to the defending stat are made here. A battle stops
//! before any other effect with code can be in play, so nothing else has to be asked.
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
mod crit;
mod effectiveness;
mod final_modifiers;
pub(crate) mod screens;
mod stab;
mod stats;
mod steps;

use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::conditions::Weather;
use crate::moves::{self, Usable};
use crate::{
    AbilityId, Arg, DamageCalculation, Effect, EffectMoment, LineKind, PokemonId, Question, RollId,
    StatusId, StepError, TypeName,
};
use base_power::{base_power, starting_power};
pub(crate) use crit::CriticalHit;
use crit::crit;
pub(crate) use effectiveness::{Effectiveness, effectiveness};
use final_modifiers::final_modifier;
pub(crate) use stab::ModifyStab;
use stab::stab;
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
    /// Its type effectiveness in steps as the damage calculation found it, once that has
    /// run, which effects reacting to the hit read rather than work it out again, as
    /// Weakness Policy does: Showdown's `typeMod` in the hit's data. `None` before then,
    /// and for an attack that works out its damage its own way or has no power, which
    /// never gets that far.
    pub effectiveness: Option<i8>,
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

/// What the damage calculation found of one hit.
pub(crate) struct Calculated {
    /// The damage, before anything that stops or changes damage being dealt.
    pub amount: u32,
    /// Whether it was a critical hit, which Anger Point asks of the hit afterwards.
    pub crit: bool,
    /// Its type effectiveness in steps, if the calculation got that far
    /// ([`Hit::effectiveness`]).
    pub effectiveness: Option<i8>,
}

impl Calculated {
    /// Damage an attack works out without its power, crit or type effectiveness.
    const fn own(amount: u32) -> Self {
        Self {
            amount,
            crit: false,
            effectiveness: None,
        }
    }
}

/// The damage one hit does, before anything that stops or changes damage being dealt,
/// whether it was a critical hit, and its type effectiveness.
///
/// # Errors
///
/// If a roll can't be made, or the hit needs something that isn't ported.
pub(crate) fn damage(battle: &mut Battle<'_>, hit: &Hit<'_>) -> Result<Calculated, StepError> {
    let mut steps = Steps(battle.tracing().then(Vec::new));
    let calculated = calculate(battle, hit, &mut steps)?;
    battle.trace_damage(|battle| DamageCalculation {
        user: battle.pokemon_ref(hit.user),
        id: hit.usable.id,
        target: battle.pokemon_ref(hit.target),
        crit: calculated.crit,
        damage: calculated.amount,
        steps: steps.0.unwrap_or_default(),
    });
    Ok(calculated)
}

fn calculate(
    battle: &mut Battle<'_>,
    hit: &Hit<'_>,
    steps: &mut Steps,
) -> Result<Calculated, StepError> {
    let data = hit.usable.data;
    // A one-hit knockout move takes all of its target's HP, with no crit or damage roll.
    if data.ohko.is_some() {
        let hp = battle.state.pokemon(hit.target).stats().hp;
        return Ok(Calculated::own(u32::from(hp)));
    }
    // Damage the move works out its own way comes next, with no rolls.
    if let Some(damage) = hit.usable.attack.and_then(|hooks| hooks.damage) {
        return Ok(Calculated::own(damage(battle, hit.user, hit.target)));
    }
    match data.damage {
        Some(Damage::Level) => return Ok(Calculated::own(LEVEL)),
        Some(Damage::Fixed(amount)) => return Ok(Calculated::own(amount)),
        None => {}
    }
    // No Champions battle reaches this: every attack in ps-data with no base power is a
    // one-hit knockout move, has a set amount, or has its own code for its damage
    // (Counter, Endeavor, Super Fang...) or its power (Grass Knot, Gyro Ball, Beat Up,
    // Fling...), all handled above or by its power hook.
    if data.base_power == 0 && hit.usable.attack.and_then(|hooks| hooks.power).is_none() {
        return Err(unported("an attack with no base power"));
    }

    let base = starting_power(battle, hit)?;
    let crit = crit(battle, hit, steps)?;
    let power = base_power(battle, hit, base, steps)?;
    if power == 0 {
        return Ok(Calculated {
            amount: 0,
            crit,
            effectiveness: None,
        });
    }
    let attack = attack_stat(battle, hit, crit, steps)?;
    let defense = defense_stat(battle, hit, crit, steps)?;
    // Showdown: trunc(trunc(trunc(trunc(2 * L / 5 + 2) * P * A) / D) / 50).
    let base = (2 * LEVEL / 5 + 2) * power * attack / defense.max(1) / 50;
    steps.push(Step::new("base-damage", None, base));
    let (amount, effectiveness) = modify(battle, hit, base, crit, steps)?;
    Ok(Calculated {
        amount,
        crit,
        effectiveness: Some(effectiveness),
    })
}

/// Champions' `modifyDamage`: the steps after the base damage, writing what Showdown
/// writes on the way, and the hit's type effectiveness in steps.
fn modify(
    battle: &mut Battle<'_>,
    hit: &Hit<'_>,
    base: u32,
    crit: bool,
    calculation: &mut Steps,
) -> Result<(u32, i8), StepError> {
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
    let effects = weather.into_iter().collect();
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

    damage = stab(battle, hit, damage, calculation)?;

    let steps = effectiveness(battle, hit)?;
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
    // Facade isn't weakened by its user's burn (`moves/facade.rs`).
    if user.status() == Some(StatusId::Brn)
        && hit.usable.category == MoveCategory::Physical
        && !battle.ability_works(hit.user, "guts")
        && !moves::facade::ignores_burn(hit.usable.id)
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
    damage = broken_through(battle, hit, damage, calculation);
    if damage == 0 {
        calculation.push(Step::new("minimum", Some(0), 1));
        return Ok((1, steps));
    }
    Ok((damage % (1 << 16), steps))
}

/// A hit on a target whose protection the move got through by its user's ability, as
/// Champions' Unseen Fist and Piercing Drill let a contact move through
/// (`moves/protect.rs`): a quarter of the damage, as a modifier, and the ability says so,
/// then the target, as for a Z-Move breaking through. Any other hit is as it was.
fn broken_through(battle: &mut Battle<'_>, hit: &Hit<'_>, damage: u32, steps: &mut Steps) -> u32 {
    let Some(&(_, ability)) = battle
        .protect_bypassed
        .iter()
        .find(|(target, _)| *target == hit.target)
    else {
        return damage;
    };
    let weakened = Modifier::QUARTER.apply(damage);
    let effects = vec![Effect::Ability(ability)];
    steps.push(changed(
        "protect",
        damage,
        weakened,
        Modifier::QUARTER,
        effects,
    ));
    let args = vec![
        battle.pokemon_arg(hit.user),
        Arg::Effect(Effect::Ability(ability)),
    ];
    battle.add(LineKind::Ability, args);
    let args = vec![battle.pokemon_arg(hit.target)];
    battle.add(LineKind::ZBroken, args);
    weakened
}

/// The weather's change to damage, by the target's weather, and the effect that changed
/// it: rain strengthens Water moves and weakens Fire moves, and the sun the other way
/// round. Cloud Nine hides the weather, and Mega Sol on the Pokémon using the move shows
/// sun to the weather's handlers (`effective_weather.rs`), so rain's does nothing then.
/// An attacker with Mega Sol makes sun's change itself: Showdown's Mega Sol runs sun's
/// handler before the weather's own, whatever the weather and even under Cloud Nine, and
/// the event (`priorityEvent`) stops there.
fn weather(battle: &Battle<'_>, hit: &Hit<'_>) -> (Modifier, Option<Effect>) {
    let (weather, by) = if battle.ability_works(hit.user, "megasol") {
        let ability = AbilityId::new("megasol").expect("an ability");
        (Weather::SunnyDay, Effect::Ability(ability))
    } else if let Some(weather) = battle.effective_weather() {
        (weather, Effect::Condition(weather.condition()))
    } else {
        return (Modifier::ONE, None);
    };
    // Each weather's handler asks for its own weather, as the target sees it.
    if battle.weather_for_move() != Some(weather) {
        return (Modifier::ONE, None);
    }
    let (stronger, weaker) = match weather {
        Weather::RainDance => (TypeName::Water, TypeName::Fire),
        Weather::SunnyDay => (TypeName::Fire, TypeName::Water),
        Weather::Sandstorm | Weather::Snowscape => return (Modifier::ONE, None),
    };
    if hit.kind() == Some(stronger) {
        (Modifier::ONE_AND_A_HALF, Some(by))
    } else if hit.kind() == Some(weaker) {
        (Modifier::HALF, Some(by))
    } else {
        (Modifier::ONE, None)
    }
}

fn unported(what: &'static str) -> StepError {
    StepError::Unported(Cow::Borrowed(what))
}
