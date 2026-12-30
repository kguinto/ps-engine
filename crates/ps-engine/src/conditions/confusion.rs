//! Confusion, a condition on a Pokémon (`confusion`), from a move's side effect such as
//! Dynamic Punch's, or from a status move's data, as Confuse Ray's (`status_move.rs`).
//!
//! It doesn't start on a Pokémon that's confused already, and Safeguard and Misty Terrain
//! keep it off (`status_guards.rs`). As it starts it says `-start|p2a: Snorlax|confusion`,
//! then rolls how many times its holder will try to move before it's over: 2 to 5, each
//! as likely, or 3 to 5 when Axe Kick confused it, as Champions' confusion has it.
//!
//! Before each move, after a flinch and a foe's Imprison and before paralysis, it counts
//! down. At 0 it ends, `-end|p2a: Snorlax|confusion`, and the move goes on. Otherwise it
//! says `-activate|p2a: Snorlax|confusion`, and a third of the time (33 in 100) its
//! holder hurts itself instead of moving: a typeless physical hit of power 40 with its
//! own Attack and Defense at their stages, which Unaware never ignores, as Showdown
//! makes the confused Pokémon its own target, and a damage roll, but nothing else the
//! damage of an attack has. The log says `-damage|p2a: Snorlax|180/235|[from] confusion`.
//!
//! Its rolls are named after its holder's position: `t3:p2a:confusion:turns`,
//! `t3:p2a:confusion:hurts-itself` and `t3:p2a:confusion:damage`.
//!
//! It also holds the state struct [`Confusion`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use crate::Visibility;
use ps_data::StatIdExceptHp;
use serde::{Deserialize, Serialize};

use super::{ConditionHooks, Volatile};
use crate::battle::Battle;
use crate::boosts::Boosts;
use crate::damage;
use crate::effects::Hooks;
use crate::modify_boost::{self, Active};
use crate::move_checks::BeforeMove;
use crate::set_status::Outcome;
use crate::trace::Bearer;
use crate::{
    Arg, ConditionId, Effect, EffectMoment, EffectName, LineKind, Moment, PokemonId, Position,
    Question, RollId, RollValue, StepError, Tag,
};

/// What the condition does beyond what's here: it says so when it ends, as it runs out
/// or is cured.
pub(crate) const HOOKS: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: None,
    end: Some(|battle, bearer, _| {
        if let Bearer::Pokemon(holder) = bearer {
            let args = vec![battle.pokemon_arg(holder), Arg::Text(ID.into())];
            battle.add(LineKind::VolatileEnd, args);
        }
    }),
    // Showdown's confusion has no `noCopy`: Baton Pass passes it on.
    no_copy: false,
    visibility: Visibility::Log,
};

/// Its id.
const ID: &str = "confusion";

/// The move whose confusion lasts at least 3 turns rather than 2, as Champions'
/// confusion has it.
const LONGER_FROM: &str = "axekick";

/// The power of the hit a confused Pokémon gives itself.
const POWER: u32 = 40;

/// Confuses a Pokémon, as Showdown's `addVolatile('confusion')`, and says how it went.
/// `source` confused it, by `effect`.
///
/// # Errors
///
/// If a roll can't be made, or an effect that would stop it returns one.
pub(crate) fn try_start(
    battle: &mut Battle<'_>,
    target: PokemonId,
    source: PokemonId,
    effect: Effect,
) -> Result<Outcome, StepError> {
    let pokemon = battle.state.pokemon(target);
    if pokemon.hp() == 0 || pokemon.volatiles().contains(ID) {
        return Ok(Outcome::Failed);
    }
    if let Some(refusal) = battle.volatile_refused(target, ID, source, effect)? {
        return Ok(refusal.into());
    }
    battle.start_volatile(target, Volatile::Confusion(Confusion { time: 0 }), None);
    let mut args = vec![battle.pokemon_arg(target), Arg::Text(ID.into())];
    // Tired out at the end of a rampage (`lockedmove.rs`).
    if effect == super::lockedmove::effect() {
        args.push(Arg::Tag(Tag::Fatigue, None));
    }
    battle.add(LineKind::VolatileStart, args);
    let Some(position) = battle.state.position(target) else {
        return Ok(Outcome::Started);
    };
    let occurrence = battle.count_use(position, name());
    let name = roll(battle, position, occurrence, Question::Turns);
    let list: &[RollValue] = if matches!(effect, Effect::Move(id) if id.as_str() == LONGER_FROM) {
        &[3, 4, 5].map(RollValue::Number)
    } else {
        &[2, 3, 4, 5].map(RollValue::Number)
    };
    let RollValue::Number(time) = battle.dice.sample(name, list)? else {
        unreachable!("only numbers are listed");
    };
    set_time(battle, target, time);
    Ok(Outcome::Started)
}

/// What confusion does at the moments the event runner runs: it counts down before its
/// holder moves (`onBeforeMove`, priority 3).
pub(crate) const EVENTS: Hooks = Hooks {
    before_move: Some(BeforeMove {
        priority: 3,
        run: |battle, _, user, _| {
            let position = battle
                .state
                .position(user)
                .expect("only a Pokémon on the field moves");
            Ok(!stops_move(battle, user, position)?)
        },
    }),
    ..Hooks::NONE
};

/// Counts confusion down before a Pokémon moves, as Showdown's `onBeforeMove` for it,
/// and says whether it stopped the move.
///
/// # Errors
///
/// If a roll can't be made.
fn stops_move(
    battle: &mut Battle<'_>,
    user: PokemonId,
    position: Position,
) -> Result<bool, StepError> {
    let Some(confusion) = battle.state.pokemon(user).volatiles().get::<Confusion>() else {
        return Ok(false);
    };
    let time = confusion.time.saturating_sub(1);
    let effect = Effect::Condition(ConditionId::new(ID).expect("a condition"));
    set_time(battle, user, time);
    if time == 0 {
        battle.end_condition(super::At::Volatile(user, ID));
        return Ok(false);
    }
    let me = battle.pokemon_arg(user);
    battle.add(LineKind::Activate, vec![me, Arg::Text(ID.into())]);
    let occurrence = battle.count_use(position, name());
    let roll_name = roll(battle, position, occurrence, Question::HurtsItself);
    if !battle.dice.chance(roll_name, 33, 100)? {
        return Ok(false);
    }
    let amount = self_hit(
        battle,
        user,
        roll(battle, position, occurrence, Question::Damage),
    )?;
    battle.damage(user, amount, Some((effect, user)))?;
    Ok(true)
}

/// The damage of the hit a confused Pokémon gives itself: Showdown's
/// `getConfusionDamage`, at level 50.
fn self_hit(battle: &mut Battle<'_>, user: PokemonId, name: RollId) -> Result<u32, StepError> {
    let boosts = stages(battle, user);
    let attack = damage::stat_at(battle, user, StatIdExceptHp::Atk, boosts.atk);
    let defense = damage::stat_at(battle, user, StatIdExceptHp::Def, boosts.def);
    let level_factor = 2 * damage::LEVEL / 5 + 2;
    let base = level_factor * POWER * attack / defense / 50 + 2;
    // Showdown keeps it to 16 bits before the damage roll.
    let base = base % (1 << 16);
    let percent = u32::from(battle.dice.damage(name)?);
    Ok((base * percent / 100).max(1))
}

/// The stages the hit a confused Pokémon gives itself uses: its own, as everyone's
/// `ModifyBoost` makes of them. Showdown makes the confused Pokémon the target of its
/// own move for the hit (`activeTarget`), so a foe's Unaware never ignores them, even
/// the Unaware of the foe the move was aimed at: Unaware ignores the stages of whoever
/// uses a move at its holder, and leaves its holder's own alone.
fn stages(battle: &Battle<'_>, user: PokemonId) -> Boosts {
    let boosts = *battle.state.pokemon(user).boosts();
    modify_boost::modified(battle, user, boosts, Active { user, target: user })
}

fn set_time(battle: &mut Battle<'_>, holder: PokemonId, time: u8) {
    battle.update_volatile(holder, ID, |volatile| {
        if let Volatile::Confusion(confusion) = volatile {
            confusion.time = time;
        }
    });
}

fn name() -> EffectName {
    Effect::Condition(ConditionId::new(ID).expect("a condition")).name()
}

/// The name of one of its rolls, in its holder's `occurrence`th use of it this turn.
fn roll(battle: &Battle<'_>, position: Position, occurrence: u8, question: Question) -> RollId {
    RollId {
        turn: battle.state.turn(),
        moment: Moment::Effect(EffectMoment {
            user: position,
            effect: name(),
            target: None,
            hit: None,
            stage: None,
        }),
        occurrence,
        question,
    }
}

/// Confusion's state: Showdown's `time`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Confusion {
    /// How many more times its holder will try to move before it's over, counting the
    /// one it ends on.
    pub time: u8,
}
