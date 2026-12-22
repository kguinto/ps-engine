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
//! The effects that can answer here are the field's weather and terrain, Helping Hand,
//! and the abilities ported with a hook for it (`effects.rs`). A battle stops before any
//! other effect with code can be in play, so nothing else has to be asked.
//!
//! Type effectiveness and the critical hit are written to the log here, as Showdown
//! does, before the damage itself.

use std::borrow::Cow;

use ps_data::{Damage, MoveCategory, OverrideOffensivePokemon, StatIdExceptHp};

use crate::battle::Battle;
use crate::effects;
use crate::grounded::Grounded;
use crate::modifier::Modifier;
use crate::moves::Usable;
use crate::speed::staged;
use crate::type_chart;
use crate::{
    AbilityId, Arg, BoostStat, ConditionId, EffectMoment, LineKind, MoveId, PokemonId, Question,
    RollId, StatusId, StepError, TypeName,
};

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
    let data = hit.usable.data;
    // A one-hit knockout move takes all of its target's HP, with no crit or damage roll.
    if data.ohko.is_some() {
        return Ok(u32::from(battle.state.pokemon(hit.target).stats().hp));
    }
    match data.damage {
        Some(Damage::Level) => return Ok(LEVEL),
        Some(Damage::Fixed(amount)) => return Ok(amount),
        None => {}
    }
    if data.base_power == 0 {
        return Err(unported("an attack with no base power"));
    }

    let crit = crit(battle, hit)?;
    let power = base_power(battle, hit);
    if power == 0 {
        return Ok(0);
    }
    let attack = attack_stat(battle, hit, crit);
    let defense = defense_stat(battle, hit, crit);
    // Showdown: trunc(trunc(trunc(trunc(2 * L / 5 + 2) * P * A) / D) / 50).
    let base = (2 * LEVEL / 5 + 2) * power * attack / defense.max(1) / 50;
    modify(battle, hit, base, crit)
}

/// Whether the hit is a critical hit. Showdown rolls 1 in 24 at the first stage, 1 in 8
/// at the second, 1 in 2 at the third and always at the fourth, and rolls at the fourth
/// too. A move that always crits doesn't roll.
fn crit(battle: &mut Battle<'_>, hit: &Hit<'_>) -> Result<bool, StepError> {
    if let Some(will) = hit.usable.data.will_crit {
        return Ok(will);
    }
    // Moves crit at stage 1 unless their data says otherwise.
    let stage = hit.usable.data.crit_ratio.unwrap_or(1).min(4);
    let odds = [0, 24, 8, 2, 1][usize::from(stage)];
    if odds == 0 {
        return Ok(false);
    }
    let name = hit.roll(battle, Question::Crit);
    battle.dice.chance(name, 1, odds)
}

/// The move's power, after effects that change it: Helping Hand (priority 10), then the
/// terrain (6).
fn base_power(battle: &Battle<'_>, hit: &Hit<'_>) -> u32 {
    let mut modifier = Modifier::ONE;
    let user = battle.state.pokemon(hit.user);
    let helping_hand = crate::EffectName::new("helpinghand").expect("an effect");
    // Showdown multiplies by 1.5 again if Helping Hand is used on the same Pokémon twice
    // in a turn, which takes Instruct or Dancer; neither is ported.
    if user.volatiles().contains_key(&helping_hand) {
        modifier = modifier.chain(Modifier::ONE_AND_A_HALF);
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
            modifier = modifier.chain(Modifier::HALF);
        } else if boosted == Some(hit.kind()) && on_ground(hit.user) {
            modifier = modifier.chain(Modifier::TERRAIN);
        }
    }
    modifier.apply(hit.usable.data.base_power).max(1)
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
fn attack_stat(battle: &Battle<'_>, hit: &Hit<'_>, crit: bool) -> u32 {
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
    // Showdown asks the user's effects, whoever's stat it is, as `ModifyAtk` or
    // `ModifySpA` by the move's category, even for Body Press, which attacks with
    // Defense: `getDamage` sets the stat back to Attack or Special Attack before the
    // event. So nothing that changes Defense, such as snow, applies to it.
    modifier(battle, hit.user, hit, |hooks| hooks.modify_attack).apply(value)
}

/// What a Pokémon's effects that change a stat make of it together, in order of
/// priority.
fn modifier(
    battle: &Battle<'_>,
    holder: PokemonId,
    hit: &Hit<'_>,
    which: fn(&effects::Hooks) -> Option<effects::ModifyStat>,
) -> Modifier {
    let mut hooks: Vec<_> = effects::of(battle, holder)
        .into_iter()
        .filter_map(|(_, hooks)| which(&hooks))
        .collect();
    hooks.sort_by_key(|hook| -hook.priority);
    hooks.into_iter().fold(Modifier::ONE, |modifier, hook| {
        (hook.run)(battle, holder, hit).map_or(modifier, |change| modifier.chain(change))
    })
}

/// The defending stat. A critical hit ignores a raised stage, and so do moves that
/// ignore the target's stages. Then the weather can change it: a sandstorm raises a
/// Rock type's Special Defense, and snow an Ice type's Defense, each rounded straight
/// away. Last, the target's effects change its Defense, such as Marvel Scale's.
fn defense_stat(battle: &Battle<'_>, hit: &Hit<'_>, crit: bool) -> u32 {
    let (_, stat) = stats(hit);
    let target = battle.state.pokemon(hit.target);
    let mut stage = target.boosts().get(boost_stat(stat));
    if hit.usable.data.ignore_defensive == Some(true) || (crit && stage > 0) {
        stage = 0;
    }
    let value = stat_at(battle, hit.target, stat, stage);
    let weather = battle.state.weather().map(|w| w.id);
    let raised = |condition: &str, kind, which| {
        weather == ConditionId::new(condition) && target.types().contains(&kind) && stat == which
    };
    let value = if raised("sandstorm", TypeName::Rock, StatIdExceptHp::Spd)
        || raised("snowscape", TypeName::Ice, StatIdExceptHp::Def)
    {
        Modifier::ONE_AND_A_HALF.apply(value)
    } else {
        value
    };
    if stat == StatIdExceptHp::Def {
        modifier(battle, hit.target, hit, |hooks| hooks.modify_defense).apply(value)
    } else {
        value
    }
}

/// Champions' `modifyDamage`: the steps after the base damage, writing what Showdown
/// writes on the way.
fn modify(battle: &mut Battle<'_>, hit: &Hit<'_>, base: u32, crit: bool) -> Result<u32, StepError> {
    let kind = hit.kind();
    let mut damage = base + 2;
    if hit.spread {
        damage = Modifier::THREE_QUARTERS.apply(damage);
    }
    damage = weather(battle, hit).apply(damage);
    if crit {
        // Not a modifier: rounded down.
        damage = damage * 3 / 2;
    }
    let name = hit.roll(battle, Question::Damage);
    let percent = battle.dice.damage(name)?;
    damage = damage * u32::from(percent) / 100;

    let user = battle.state.pokemon(hit.user);
    if user.types().contains(&kind) {
        damage = Modifier::ONE_AND_A_HALF.apply(damage);
    }

    let target_types = battle.state.pokemon(hit.target).types().to_vec();
    let steps = type_chart::effectiveness(battle.patch, kind, &target_types).clamp(-6, 6);
    let target = Arg::Pokemon(battle.pokemon_ref(hit.target));
    if steps > 0 {
        let args = vec![target.clone(), Arg::Number(i32::from(steps.min(2)))];
        battle.add(LineKind::SuperEffective, args);
        damage <<= steps;
    } else if steps < 0 {
        let args = vec![target.clone(), Arg::Number(i32::from((-steps).min(2)))];
        battle.add(LineKind::Resisted, args);
        damage >>= -steps;
    }
    if crit {
        battle.add(LineKind::Crit, vec![target]);
    }

    let user = battle.state.pokemon(hit.user);
    let guts = AbilityId::new("guts").expect("an ability");
    if user.status() == Some(StatusId::Brn)
        && hit.usable.data.category == MoveCategory::Physical
        && user.ability() != guts
    {
        damage = Modifier::HALF.apply(damage);
    }
    // No final modifiers are ported.
    if damage == 0 {
        return Ok(1);
    }
    Ok(damage % (1 << 16))
}

/// The weather's change to damage, by the target's weather: rain strengthens Water moves
/// and weakens Fire moves, and the sun the other way round.
fn weather(battle: &Battle<'_>, hit: &Hit<'_>) -> Modifier {
    let Some(weather) = battle.state.weather() else {
        return Modifier::ONE;
    };
    let (stronger, weaker) = match weather.id.as_str() {
        "raindance" => (TypeName::Water, TypeName::Fire),
        "sunnyday" => (TypeName::Fire, TypeName::Water),
        _ => return Modifier::ONE,
    };
    if hit.kind() == stronger {
        Modifier::ONE_AND_A_HALF
    } else if hit.kind() == weaker {
        Modifier::HALF
    } else {
        Modifier::ONE
    }
}

fn unported(what: &'static str) -> StepError {
    StepError::Unported(Cow::Borrowed(what))
}
