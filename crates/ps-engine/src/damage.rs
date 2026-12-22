//! How much damage one hit of an attack does to one target: Showdown's `getDamage` and
//! Champions' `modifyDamage`.
//!
//! First the critical hit is rolled, then the move's power, the attacker's attacking stat
//! and the target's defending stat are worked out, each with its stage and then what
//! effects make of it. They give the base damage, which goes through Champions' steps in
//! order: two is added, then the spread modifier, the weather, a critical hit, the
//! damage roll, the same-type bonus, type effectiveness, a burn, and the final
//! modifiers. Damage of 0 becomes 1, and it's cut to 16 bits.
//!
//! Every step is in whole numbers with Showdown's rounding (`modifier.rs`). Effects that
//! answer the same question chain their multipliers, and the result is applied once.
//! The effects that can answer here are the field's weather and terrain, Helping Hand,
//! and the abilities ported with a hook for it (`effects.rs`). A battle stops before any
//! other effect with code can be in play, so nothing else has to be asked.
//!
//! Type effectiveness and the critical hit are written to the log here, as Showdown
//! does, before the damage itself.
//!
//! When the step's trace is on, each step is kept with its rounding and the effects that
//! changed it ([`Steps`]), named as the harness names Showdown's, and the calculation goes
//! in the trace once it's done. When it's off, nothing is kept.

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
    AbilityId, Arg, BoostStat, CalculationStep, ConditionId, DamageCalculation, Effect,
    EffectMoment, LineKind, MoveId, PokemonId, Question, RollId, StatusId, StepError, TypeName,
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

/// The steps of a calculation, kept only when the trace is on.
struct Steps(Option<Vec<CalculationStep>>);

impl Steps {
    fn push(&mut self, step: Step) {
        if let Some(steps) = &mut self.0 {
            steps.push(CalculationStep {
                name: step.name,
                from: step.from,
                to: step.to,
                modifier: step.modifier.map(Modifier::in_4096ths),
                stage: step.stage,
                effects: step.effects,
            });
        }
    }

    /// Whether they're kept, for work that's only needed for them.
    const fn kept(&self) -> bool {
        self.0.is_some()
    }
}

/// A step, before it's kept.
struct Step {
    name: &'static str,
    from: Option<u32>,
    to: u32,
    modifier: Option<Modifier>,
    stage: Option<i8>,
    effects: Vec<Effect>,
}

impl Step {
    const fn new(name: &'static str, from: Option<u32>, to: u32) -> Self {
        Self {
            name,
            from,
            to,
            modifier: None,
            stage: None,
            effects: Vec::new(),
        }
    }

    fn by(mut self, modifier: Modifier) -> Self {
        self.modifier = Some(modifier);
        self
    }

    const fn at_stage(mut self, stage: i8) -> Self {
        self.stage = Some(stage);
        self
    }

    fn with(mut self, effects: Vec<Effect>) -> Self {
        self.effects = effects;
        self
    }
}

/// Whether the hit is a critical hit. Showdown rolls 1 in 24 at the first stage, 1 in 8
/// at the second, 1 in 2 at the third and always at the fourth, and rolls at the fourth
/// too. A move that always crits doesn't roll.
fn crit(battle: &mut Battle<'_>, hit: &Hit<'_>, steps: &mut Steps) -> Result<bool, StepError> {
    // Moves crit at stage 1 unless their data says otherwise.
    let ratio = hit.usable.data.crit_ratio.unwrap_or(1);
    let (from, to) = (u32::from(ratio), u32::from(ratio.min(4)));
    steps.push(Step::new("crit-stage", Some(from), to));
    if let Some(will) = hit.usable.data.will_crit {
        return Ok(will);
    }
    let stage = ratio.min(4);
    let odds = [0, 24, 8, 2, 1][usize::from(stage)];
    if odds == 0 {
        return Ok(false);
    }
    let name = hit.roll(battle, Question::Crit);
    battle.dice.chance(name, 1, odds)
}

/// The move's power, after effects that change it: Helping Hand (priority 10), then the
/// terrain (6).
fn base_power(battle: &Battle<'_>, hit: &Hit<'_>, steps: &mut Steps) -> u32 {
    let mut modifier = Modifier::ONE;
    let mut effects = Vec::new();
    let user = battle.state.pokemon(hit.user);
    let helping_hand = crate::EffectName::new("helpinghand").expect("an effect");
    // Showdown multiplies by 1.5 again if Helping Hand is used on the same Pokémon twice
    // in a turn, which takes Instruct or Dancer; neither is ported.
    if user.volatiles().contains_key(&helping_hand) {
        modifier = modifier.chain(Modifier::ONE_AND_A_HALF);
        effects.push(Effect::Move(MoveId::new("helpinghand").expect("a move")));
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
            effects.push(Effect::Move(terrain));
        } else if boosted == Some(hit.kind()) && on_ground(hit.user) {
            modifier = modifier.chain(Modifier::TERRAIN);
            effects.push(Effect::Move(terrain));
        }
    }
    let base = hit.usable.data.base_power;
    let power = modifier.apply(base).max(1);
    steps.push(changed("base-power", base, power, modifier, effects));
    power
}

/// A step that multiplies, with the effects that changed it. One that changed nothing
/// has no multiplier, as in Showdown's trace.
fn changed(
    name: &'static str,
    from: u32,
    to: u32,
    modifier: Modifier,
    effects: Vec<Effect>,
) -> Step {
    let step = Step::new(name, Some(from), to).with(effects);
    if modifier == Modifier::ONE {
        step
    } else {
        step.by(modifier)
    }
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
/// stage. Then the user's effects change it, by the stat the move's category uses.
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
    // Showdown asks the user's effects, whoever's stat it is.
    let mut modifier = Modifier::ONE;
    let mut effects = Vec::new();
    let mut hooks: Vec<_> = effects::of(battle, hit.user)
        .into_iter()
        .filter_map(|(effect, hooks)| hooks.modify_attack.map(|hook| (effect, hook)))
        .collect();
    hooks.sort_by_key(|(_, hook)| -hook.priority);
    for (effect, hook) in hooks {
        if let Some(change) = (hook.run)(battle, hit.user, hit) {
            modifier = modifier.chain(change);
            effects.push(effect);
        }
    }
    let attack = modifier.apply(value);
    steps.push(changed("attack", value, attack, modifier, effects));
    attack
}

/// The defending stat. A critical hit ignores a raised stage, and so do moves that
/// ignore the target's stages. Then the weather can change it: a sandstorm raises a
/// Rock type's Special Defense, and snow an Ice type's Defense, each rounded straight
/// away.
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
    let (defense, modifier, effects) = match weather {
        Some(id)
            if raised("sandstorm", TypeName::Rock, StatIdExceptHp::Spd)
                || raised("snowscape", TypeName::Ice, StatIdExceptHp::Def) =>
        {
            let raised = Modifier::ONE_AND_A_HALF;
            (raised.apply(value), raised, vec![Effect::Condition(id)])
        }
        _ => (value, Modifier::ONE, Vec::new()),
    };
    steps.push(changed("defence", value, defense, modifier, effects));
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
    // No final modifiers are ported.
    calculation.push(Step::new("final", Some(damage), damage));
    if damage == 0 {
        calculation.push(Step::new("minimum", Some(0), 1));
        return Ok(1);
    }
    Ok(damage % (1 << 16))
}

/// The weather's change to damage, by the target's weather: rain strengthens Water moves
/// and weakens Fire moves, and the sun the other way round.
/// The weather that changed it, if one did.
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
