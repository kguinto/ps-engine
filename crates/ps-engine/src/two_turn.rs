//! Moves that charge on one turn and strike on the next, such as Bounce and Phantom
//! Force: Showdown's `twoturnmove` condition, and the moves' own conditions, which keep
//! their user out of reach in between.
//!
//! Charging is the move's `onTryMove`, which comes after its PP is taken, its `move` line
//! and Pressure, and before Damp and Metronome's count (`use_move.rs`). Without its own
//! condition, the user charges: `-prepare|p1a: Gengar|Phantom Force`, then `twoturnmove`
//! starts, and as it starts, the move's own condition (both last 2 turns, counting this
//! one), and `[still]` hides the target on the `move` line. Then the move stops there,
//! with no `-fail`; it counts as not having worked, and the effects that act after a move
//! still do. Showdown's `ChargeMove` event comes between the line and the conditions, for
//! Power Herb, which isn't in Champions.
//!
//! Until the next turn's move, `twoturnmove` locks the user into it (`onLockMove`,
//! `options/lock.rs`), as with recharging (`recharge.rs`): it's trapped openly
//! (`options/restrictions.rs`), its request offers only the move, with no PP or target
//! (`options.rs`), and choosing its first move, or leaving the choice to Showdown,
//! chooses it, aimed where it was aimed when it charged (`turn_choice.rs`).
//!
//! Striking, the move takes no PP and no Pressure, and its `move` line ends
//! `[from] lockedmove`. Its `onTryMove` finds its own condition, takes it away, and the
//! move goes on as any other. `twoturnmove` stays until it runs out at the end of the
//! turn.
//!
//! While the move's own condition is there, moves aimed at its holder miss it, as the
//! first of the steps that decide which targets a move reaches (`hit_steps.rs`): Bounce
//! is reached only by a few moves, Phantom Force by none. Terrains don't heal it or keep
//! a status off it (`conditions/terrain.rs`, `status_guards.rs`). Gravity brings down a
//! Pokémon in the middle of Bounce (`moves/gravity.rs`).
//!
//! A strike stopped before it's used, as by paralysis, ends `twoturnmove`
//! (`onMoveAborted`), which takes the move's condition with it (`onEnd`). If its user also
//! has Charge, whose `onMoveAborted` runs at the same time, Showdown shuffles the two:
//! `t3:p1a:phantomforce:move-aborted:effect-order` settles that. Its order changes nothing
//! seen, as Charge only ends after an Electric move, but it uses a random number.
//!
//! It also holds the state structs [`Bounce`], [`PhantomForce`] and [`TwoTurnMove`],
//! which the matching variants of [`Volatile`](crate::conditions::Volatile) wrap.

use crate::Visibility;
use crate::battle::Battle;
use crate::conditions::{At, ConditionHooks, ConditionKind, Volatile};
use crate::effects::Hooks;
use crate::moves::charge::Charge;
use crate::moves::{AttackHooks, Usable, charge};
use crate::trace::Bearer;
use crate::{
    Arg, ConditionId, Effect, EffectMoment, Handler, LineKind, Locked, Moment, MoveId, Pokemon,
    PokemonId, Position, Question, RollId, Stage, StepError, Tag, TypeName,
};
use serde::{Deserialize, Serialize};

/// Showdown's id for the condition.
const ID: &str = "twoturnmove";

/// How many turns the conditions last, counting the one they start in.
const TURNS: u8 = 2;

/// What Bounce and Phantom Force do beyond their data: charge or strike.
pub(crate) const HOOKS: AttackHooks = AttackHooks {
    try_move: Some(try_move),
    ..AttackHooks::NONE
};

/// What `twoturnmove` does: it lasts two turns, and takes the move's own condition with
/// it when it ends.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: None,
    end: Some(end),
    no_copy: false,
    // It has no line of its own.
    visibility: Visibility::Internal,
    drag_out: None,
};

/// What the moves' own conditions do beyond keeping their holder out of reach: they last
/// two turns.
pub(crate) const MOVE_CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: None,
    end: None,
    no_copy: false,
    // It has no line of its own.
    visibility: Visibility::Internal,
    drag_out: None,
};

/// Takes away the move's own condition, whichever it is. Showdown keeps which in the
/// condition's state, which is gone by now, but a Pokémon can only have one of them.
fn end(battle: &mut Battle<'_>, bearer: Bearer, _: Effect) {
    let Bearer::Pokemon(holder) = bearer else {
        return;
    };
    remove_own(battle, holder);
}

fn remove_own(battle: &mut Battle<'_>, holder: PokemonId) {
    battle.remove_condition(At::Volatile(holder, "bounce"));
    battle.remove_condition(At::Volatile(holder, "phantomforce"));
}

/// The move's own condition, to start as it charges.
fn own(id: MoveId) -> Volatile {
    match id.as_str() {
        "bounce" => Volatile::Bounce(Bounce {}),
        "phantomforce" => Volatile::PhantomForce(PhantomForce {}),
        other => unreachable!("{other} isn't a two-turn move the engine has"),
    }
}

/// The move's `onTryMove`: charges, or strikes if it charged last turn. Says whether the
/// move goes on. `target` is the position it was aimed at, if one was chosen.
pub(crate) fn try_move(
    battle: &mut Battle<'_>,
    user: PokemonId,
    id: MoveId,
    target: Option<Position>,
) -> Result<bool, StepError> {
    let own = own(id);
    if battle
        .state
        .pokemon(user)
        .volatiles()
        .find(own.id())
        .is_some()
    {
        battle.remove_condition(At::Volatile(user, own.id()));
        return Ok(true);
    }
    let args = vec![battle.pokemon_arg(user), Arg::Effect(Effect::Move(id))];
    battle.add(LineKind::Prepare, args);
    let charging = TwoTurnMove {
        move_id: id,
        target,
    };
    battle.start_volatile(user, Volatile::TwoTurnMove(charging), Some(TURNS));
    battle.start_volatile(user, own, Some(TURNS));
    battle.attr_last_move(Tag::Still, None)?;
    Ok(false)
}

/// What `twoturnmove` does at the moments the event runner runs: it locks its holder
/// into striking with the move it charged (`onLockMove`, `options/lock.rs`).
pub(crate) const EVENTS: Hooks = Hooks {
    lock_move: Some(|state, pokemon| {
        let charging = state.pokemon(pokemon).volatiles().get::<TwoTurnMove>()?;
        Some(Locked::Move(charging.move_id))
    }),
    ..Hooks::NONE
};

/// Where a Pokémon locked into striking with a two-turn move aims it: where it was aimed
/// as it charged, as Showdown's `chooseMove` reads it from the move's own condition's
/// `targetLoc`.
pub(crate) fn aimed_at(pokemon: &Pokemon) -> Option<Position> {
    pokemon.volatiles().get::<TwoTurnMove>()?.target
}

/// Whether a Pokémon is out of reach in the middle of a two-turn move, as Showdown's
/// `isSemiInvulnerable`.
pub(crate) fn semi_invulnerable(pokemon: &Pokemon) -> bool {
    let volatiles = pokemon.volatiles();
    volatiles.get::<Bounce>().is_some() || volatiles.get::<PhantomForce>().is_some()
}

/// Whether a target in the middle of a two-turn move dodges a move aimed at it, as
/// Showdown's `hitStepInvulnerabilityEvent` and the moves' conditions'
/// `onInvulnerability`: Bounce lets through only moves that reach the sky, and Phantom
/// Force nothing. Helping Hand always reaches its target, as does Toxic used by a Poison
/// type. The caller writes the miss.
pub(crate) fn dodges(
    battle: &mut Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    target: PokemonId,
) -> bool {
    const REACH_THE_SKY: [&str; 7] = [
        "gust",
        "twister",
        "skyuppercut",
        "thunder",
        "hurricane",
        "smackdown",
        "thousandarrows",
    ];
    let id = usable.id.as_str();
    let poison_toxic = id == "toxic"
        && battle
            .state
            .pokemon(user)
            .types()
            .contains(&TypeName::Poison);
    if id == "helpinghand" || poison_toxic {
        return false;
    }
    let volatiles = battle.state.pokemon(target).volatiles();
    let dodger = if volatiles.get::<PhantomForce>().is_some() {
        "phantomforce"
    } else if volatiles.get::<Bounce>().is_some() && !REACH_THE_SKY.contains(&id) {
        "bounce"
    } else {
        return false;
    };
    let effect = Effect::Move(MoveId::new(dodger).expect("a move"));
    battle.trace_handler(effect, Bearer::Pokemon(target), Handler::Invulnerability);
    true
}

/// Showdown's `MoveAborted` for a move stopped before it was used: `twoturnmove`'s
/// handler, which ends the charge, and Charge's, which ends Charge after an Electric move
/// (`moves/charge.rs`). With both, they're tied, and Showdown shuffles them: the roll
/// `t3:p1a:phantomforce:move-aborted:effect-order` settles it.
///
/// # Errors
///
/// If the tie can't be rolled.
pub(crate) fn move_aborted(
    battle: &mut Battle<'_>,
    user: PokemonId,
    position: Position,
    id: MoveId,
) -> Result<(), StepError> {
    let volatiles = battle.state.pokemon(user).volatiles();
    let charging = volatiles.get::<TwoTurnMove>().is_some();
    let charged = volatiles.get::<Charge>().is_some();
    let mut order = Vec::new();
    if charged {
        order.push((position, Effect::Move(charge::id()).name()));
    }
    if charging {
        let own = Effect::Condition(ConditionId::new(ID).expect("a condition"));
        order.push((position, own.name()));
    }
    if order.len() > 1 {
        let effect = Effect::Move(id).name();
        let name = RollId {
            turn: battle.state.turn(),
            moment: Moment::Effect(EffectMoment {
                user: position,
                effect,
                target: None,
                hit: None,
                stage: Some(Stage::MoveAborted),
            }),
            occurrence: battle.next_use(position, effect),
            question: Question::EffectOrder,
        };
        order = battle.dice.effect_order(name, &[order])?.concat();
    }
    for (_, effect) in order {
        if effect.as_str() == ID {
            battle.remove_condition(At::Volatile(user, ID));
            remove_own(battle, user);
        } else {
            charge::move_aborted(battle, user, id);
        }
    }
    Ok(())
}

/// Brings a Pokémon down from Bounce, as Gravity does as it starts: both conditions go,
/// and its move this turn is canceled if it hasn't moved yet. Says whether it was up.
pub(crate) fn bring_down(battle: &mut Battle<'_>, pokemon: PokemonId) -> bool {
    if battle
        .state
        .pokemon(pokemon)
        .volatiles()
        .get::<Bounce>()
        .is_none()
    {
        return false;
    }
    battle.remove_condition(At::Volatile(pokemon, "bounce"));
    // Showdown's `queue.cancelMove`: `turn.rs` drops the move of whoever isn't pending.
    battle.pending.retain(|id| *id != pokemon);
    battle.remove_condition(At::Volatile(pokemon, ID));
    true
}

/// Bounce's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bounce {}

/// Phantom Force's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PhantomForce {}

/// The state of charging a move that strikes next turn: the move, which Showdown keeps
/// as `effectState.move`, and where it was aimed, which Showdown keeps on the move's own
/// condition as `targetLoc`. Both conditions start and end together, so keeping it here
/// comes to the same thing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TwoTurnMove {
    /// The move.
    #[serde(rename = "move")]
    pub move_id: MoveId,
    /// The position it was aimed at, if one was chosen.
    pub target: Option<Position>,
}
