//! Moves that charge on one turn and strike on the next, such as Solar Beam, Fly and
//! Phantom Force: Showdown's `twoturnmove` condition, and the moves' own conditions.
//!
//! Charging is the move's `onTryMove`, which comes after its PP is taken, its `move` line
//! and Pressure, and before Damp and Metronome's count (`use_move.rs`). The user charges:
//! `-prepare|p1a: Gengar|Phantom Force`. A few moves then raise a stat, or strike at once
//! in the right weather (`charge_turn.rs`). Otherwise `twoturnmove` starts, and as it
//! starts, the move's own condition (`own`), and `[still]` hides the target on the `move`
//! line. Then the move stops there, with no `-fail`; it counts as not having worked, and
//! the effects that act after a move still do. Showdown's `ChargeMove` event comes
//! between the line and the conditions, for Power Herb, which isn't in Champions.
//!
//! A move's own condition is the one in its data, such as Fly's, which lasts 2 turns,
//! counting this one, and keeps its holder out of reach (`semi_invulnerable.rs`). A move
//! with none, such as Solar Beam, gets a condition named after it all the same, as
//! Showdown's `addVolatile` makes one from any id, but with no handlers and no end of its
//! own ([`Charging`]).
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
//! turn. Gravity and Smack Down bring down a Pokémon in the middle of Fly or Bounce,
//! ending both conditions, and it doesn't strike if it hasn't moved yet
//! ([`bring_down`]).
//!
//! A strike stopped before it's used, as by paralysis, sleep or a flinch, ends
//! `twoturnmove` (`onMoveAborted`, its hook table's entry for the `MoveAborted` event,
//! `move_aborted.rs`), which takes the move's condition with it (`onEnd`). If its user
//! also has Charge, whose `onMoveAborted` runs at the same time, the event runner
//! settles the tie with `t3:p1a:phantomforce:move-aborted:effect-order`. Its order changes
//! nothing seen, as Charge only ends after an Electric move, but it uses a random number.
//!
//! It also holds the state structs [`Charging`] and [`TwoTurnMove`], which the matching
//! variants of [`Volatile`](crate::conditions::Volatile) wrap.

use crate::MoveResult;
use crate::Visibility;
use crate::battle::Battle;
use crate::charge_turn;
use crate::conditions::{At, ConditionHooks, ConditionKind, Volatile};
use crate::effects::Hooks;
use crate::move_aborted::MoveAborted;
use crate::moves::{AttackHooks, Usable};
use crate::prepare_hit;
use crate::semi_invulnerable::{Bounce, Dig, Dive, Fly, PhantomForce};
use crate::targets;
use crate::trace::Bearer;
use crate::{
    Arg, Effect, EffectMoment, LineKind, Locked, Moment, MoveId, Pokemon, PokemonId, Position,
    Question, RollId, StepError, Tag,
};
use serde::{Deserialize, Serialize};

/// Showdown's id for the condition.
const ID: &str = "twoturnmove";

/// How many turns the conditions last, counting the one they start in.
const TURNS: u8 = 2;

/// The ids of the moves' own conditions.
const OWN: [&str; 10] = [
    "bounce",
    "dig",
    "dive",
    "electroshot",
    "fly",
    "meteorbeam",
    "phantomforce",
    "skyattack",
    "solarbeam",
    "solarblade",
];

/// What the two-turn moves do beyond their data: charge or strike.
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
};

/// What the moves' own conditions in their data do beyond keeping their holder out of
/// reach: they last two turns.
pub(crate) const MOVE_CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: None,
    end: None,
    no_copy: false,
    // It has no line of its own.
    visibility: Visibility::Internal,
};

/// What the condition named after a move with none in its data does: nothing.
pub(crate) const CHARGING: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: None,
    end: None,
    no_copy: false,
    visibility: Visibility::Internal,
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
    for id in OWN {
        battle.remove_condition(At::Volatile(holder, id));
    }
}

/// The move's own condition, to start as it charges, and how many turns it lasts.
fn own(id: MoveId) -> (Volatile, Option<u8>) {
    let charging = Charging {};
    let own = match id.as_str() {
        "bounce" => Volatile::Bounce(Bounce {}),
        "dig" => Volatile::Dig(Dig {}),
        "dive" => Volatile::Dive(Dive {}),
        "fly" => Volatile::Fly(Fly {}),
        "phantomforce" => Volatile::PhantomForce(PhantomForce {}),
        "electroshot" => return (Volatile::ElectroShot(charging), None),
        "meteorbeam" => return (Volatile::MeteorBeam(charging), None),
        "skyattack" => return (Volatile::SkyAttack(charging), None),
        "solarbeam" => return (Volatile::SolarBeam(charging), None),
        "solarblade" => return (Volatile::SolarBlade(charging), None),
        other => unreachable!("{other} isn't a two-turn move the engine has"),
    };
    (own, Some(TURNS))
}

/// The move's `onTryMove`: charges, or strikes if it charged last turn. Gives how the
/// move went if it stops, or `None` if it goes on. `defender` is whom it's aimed at now.
///
/// It strikes where it was aimed as it charged: the position its user's last move was
/// aimed at, Showdown's `lastMoveTargetLoc` (`last_move.rs`), which is the one chosen, or
/// for a move chosen with none, as by the automatic choice or Encore, the foe picked for
/// it as the choice was made, even if that one fainted and it charged at another
/// (`first_pick.rs`). A move called by another keeps no such position, so it's
/// worked out apart ([`called_target`]).
pub(crate) fn try_move(
    battle: &mut Battle<'_>,
    user: PokemonId,
    usable: &mut Usable,
    defender: Option<PokemonId>,
) -> Result<Option<MoveResult>, StepError> {
    let id = usable.id;
    let (own, turns) = own(id);
    if battle
        .state
        .pokemon(user)
        .volatiles()
        .find(own.id())
        .is_some()
    {
        battle.remove_condition(At::Volatile(user, own.id()));
        return Ok(None);
    }
    let user_arg = battle.pokemon_arg(user);
    battle.add(
        LineKind::Prepare,
        vec![user_arg.clone(), Arg::Effect(Effect::Move(id))],
    );
    charge_turn::raise(battle, user, id)?;
    if charge_turn::weather_skips(battle, user, id) {
        battle.attr_last_move(Tag::Still, None)?;
        let mut args = vec![user_arg, Arg::Effect(Effect::Move(id))];
        args.extend(defender.map(|defender| battle.pokemon_arg(defender)));
        battle.add_anim_line(args);
        return Ok(None);
    }
    let target = if usable.source.is_some() {
        called_target(battle, user, id, defender)?
    } else {
        // Already this move's: it's written as the move takes its PP (`use_move.rs`),
        // before the move is used, as Showdown's `moveUsed` comes before `useMove`.
        battle.state.pokemon(user).last_move_target()
    };
    let charging = TwoTurnMove {
        move_id: id,
        target,
    };
    battle.start_volatile(user, Volatile::TwoTurnMove(charging), Some(TURNS));
    battle.start_volatile(user, own, turns);
    battle.attr_last_move(Tag::Still, None)?;
    // As `twoturnmove` starts, it runs what acts as a move gets ready to hit, such as
    // Protean, which changes its user's type on the charging turn too.
    prepare_hit::run_others(battle, usable, user, false)?;
    // Showdown's `onTryMove` gives `null` as it charges.
    Ok(Some(MoveResult::Skipped))
}

/// Where a move called by another, as by Copycat, strikes next turn: where `defender`
/// is, or if it has fainted, one of the foes' positions at random, fainted or not, as
/// Showdown's `sample` of `foes(true)`. The pick is named as the move's random target,
/// which it can't have picked too, as that needs a foe that hasn't fainted. Showdown
/// leaves out a move aimed at its user, which no two-turn move is.
fn called_target(
    battle: &mut Battle<'_>,
    user: PokemonId,
    id: MoveId,
    defender: Option<PokemonId>,
) -> Result<Option<Position>, StepError> {
    let Some(mut defender) = defender else {
        return Ok(None);
    };
    if battle.fainted(defender) {
        let foes: Vec<PokemonId> = battle
            .state
            .active()
            .into_iter()
            .map(|(_, id)| id)
            .filter(|id| id.side != user.side)
            .collect();
        let position = battle
            .state
            .position(user)
            .expect("its user is on the field");
        let effect = Effect::Move(id).name();
        let name = RollId {
            turn: battle.state.turn(),
            moment: Moment::Effect(EffectMoment {
                user: position,
                effect,
                target: None,
                hit: None,
                stage: None,
            }),
            occurrence: battle.next_use(position, effect) - 1,
            question: Question::Target,
        };
        if let Some(picked) = targets::pick(battle, name, &foes)? {
            defender = picked;
        }
    }
    Ok(battle.state.position(defender))
}

/// What `twoturnmove` does at the moments the event runner runs: it locks its holder
/// into striking with the move it charged (`onLockMove`, `options/lock.rs`), and ends,
/// with the move's own condition, if the strike is stopped before it's used
/// (`onMoveAborted`, `move_aborted.rs`).
pub(crate) const EVENTS: Hooks = Hooks {
    lock_move: Some(|state, pokemon| {
        let charging = state.pokemon(pokemon).volatiles().get::<TwoTurnMove>()?;
        Some(Locked::Move(charging.move_id))
    }),
    move_aborted: Some(MoveAborted {
        priority: 0,
        run: |battle, _, user, _| {
            battle.remove_condition(At::Volatile(user, ID));
            remove_own(battle, user);
            Ok(())
        },
    }),
    ..Hooks::NONE
};

/// Where a Pokémon locked into striking with a two-turn move aims it: where it was aimed
/// as it charged, as Showdown's `chooseMove` reads it from the move's own condition's
/// `targetLoc`.
pub(crate) fn aimed_at(pokemon: &Pokemon) -> Option<Position> {
    pokemon.volatiles().get::<TwoTurnMove>()?.target
}

/// Brings a Pokémon down from Fly or Bounce, as Gravity does as it starts and Smack
/// Down does as it hits (`moves/smackdown.rs`): both conditions go, and its move this
/// turn is canceled if it hasn't moved yet, only the first if it has two to come, as
/// Showdown's `cancelMove` does. Says whether it was up.
pub(crate) fn bring_down(battle: &mut Battle<'_>, pokemon: PokemonId) -> bool {
    let volatiles = battle.state.pokemon(pokemon).volatiles();
    let up = if volatiles.get::<Bounce>().is_some() {
        "bounce"
    } else if volatiles.get::<Fly>().is_some() {
        "fly"
    } else {
        return false;
    };
    battle.remove_condition(At::Volatile(pokemon, up));
    // Showdown's `queue.cancelMove`, which cancels only the first of its moves still to
    // come: `turn.rs` drops it once it's no longer pending.
    if let Some(place) = battle.pending.iter().position(|id| *id == pokemon) {
        battle.pending.remove(place);
    }
    battle.remove_condition(At::Volatile(pokemon, ID));
    true
}

/// The state of the condition named after a two-turn move that has none in its data,
/// such as Solar Beam, which only marks that it charged: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Charging {}

/// The state of charging a move that strikes next turn: the move, which Showdown keeps
/// as `effectState.move`, and where it was aimed, which Showdown keeps on the move's own
/// condition as `targetLoc`. Both conditions start and end together, so keeping it here
/// comes to the same thing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct TwoTurnMove {
    /// The move.
    #[serde(rename = "move")]
    pub move_id: MoveId,
    /// The position it was aimed at, if it was aimed at one: the one chosen, or picked
    /// for it when none was.
    pub target: Option<Position>,
}
