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
//! first of the steps that decide which targets a move reaches (`hit_steps.rs`), through
//! the `Invulnerability` event (`invulnerability.rs`): Bounce and Dig are reached only by
//! a few moves, Phantom Force by none, unless No Guard or Lock-On lets the move through.
//! Dig's holder also takes twice the damage from the moves that reach it, and isn't hurt
//! by the sandstorm. Terrains don't heal it or keep a status off it
//! (`conditions/terrain.rs`, `status_guards.rs`). Gravity brings down a Pokémon in the
//! middle of Bounce (`moves/gravity.rs`).
//!
//! A strike stopped before it's used, as by paralysis, ends `twoturnmove`
//! (`onMoveAborted`, its hook table's entry for the `MoveAborted` event,
//! `move_aborted.rs`), which takes the move's condition with it (`onEnd`). If its user
//! also has Charge, whose `onMoveAborted` runs at the same time, the event runner
//! settles the tie with `t3:p1a:phantomforce:move-aborted:effect-order`. Its order changes
//! nothing seen, as Charge only ends after an Electric move, but it uses a random number.
//!
//! It also holds the state structs [`Bounce`], [`Dig`], [`PhantomForce`] and
//! [`TwoTurnMove`], which the matching variants of [`Volatile`](crate::conditions::Volatile)
//! wrap.

use crate::Visibility;
use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::conditions::{At, ConditionHooks, ConditionKind, Volatile};
use crate::effects::{Hooks, ModifyDamage};
use crate::invulnerability::{Invulnerability, Reach};
use crate::move_aborted::MoveAborted;
use crate::moves::AttackHooks;
use crate::status_immunity::{Immunity, ImmunityTo};
use crate::trace::Bearer;
use crate::{Arg, Effect, LineKind, Locked, MoveId, Pokemon, PokemonId, Position, StepError, Tag};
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
    battle.remove_condition(At::Volatile(holder, "dig"));
    battle.remove_condition(At::Volatile(holder, "phantomforce"));
}

/// The move's own condition, to start as it charges.
fn own(id: MoveId) -> Volatile {
    match id.as_str() {
        "bounce" => Volatile::Bounce(Bounce {}),
        "dig" => Volatile::Dig(Dig {}),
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

/// Whether a Pokémon is out of reach in the middle of a two-turn move, as Showdown's
/// `isSemiInvulnerable`.
pub(crate) fn semi_invulnerable(pokemon: &Pokemon) -> bool {
    let volatiles = pokemon.volatiles();
    volatiles.get::<Bounce>().is_some()
        || volatiles.get::<Dig>().is_some()
        || volatiles.get::<PhantomForce>().is_some()
}

/// What Bounce's condition does at the moments the event runner runs: its holder dodges
/// every move but those that reach the sky (`onInvulnerability`, `invulnerability.rs`).
pub(crate) const BOUNCE_EVENTS: Hooks = Hooks {
    invulnerability: Some(Invulnerability {
        priority: 0,
        run: |_, _, _, _, id| {
            const REACH_THE_SKY: [&str; 7] = [
                "gust",
                "twister",
                "skyuppercut",
                "thunder",
                "hurricane",
                "smackdown",
                "thousandarrows",
            ];
            Ok((!REACH_THE_SKY.contains(&id.as_str())).then_some(Reach::Dodged))
        },
    }),
    ..Hooks::NONE
};

/// The moves that reach a Pokémon in the middle of Dig, and do twice the damage to it.
const REACH_UNDERGROUND: [&str; 2] = ["earthquake", "magnitude"];

/// What Dig's condition does at the moments the event runner runs: its holder dodges
/// every move but those that reach underground (`onInvulnerability`,
/// `invulnerability.rs`), which do twice the damage to it, as a final modifier
/// (`onSourceModifyDamage`, `damage/final_modifiers.rs`), and the sandstorm doesn't hurt
/// it (`onImmunity`, `status_immunity.rs`). Showdown's immunity to hail too isn't needed,
/// as Champions has no hail.
pub(crate) const DIG_EVENTS: Hooks = Hooks {
    invulnerability: Some(Invulnerability {
        priority: 0,
        run: |_, _, _, _, id| {
            Ok((!REACH_UNDERGROUND.contains(&id.as_str())).then_some(Reach::Dodged))
        },
    }),
    source_modify_damage: Some(ModifyDamage {
        priority: 0,
        run: |_, _, hit, _| {
            Ok(REACH_UNDERGROUND
                .contains(&hit.usable.id.as_str())
                .then_some(Modifier::DOUBLE))
        },
    }),
    immunity: Some(Immunity {
        priority: 0,
        run: |_, _, _, to| to == ImmunityTo::Sandstorm,
    }),
    ..Hooks::NONE
};

/// What Phantom Force's condition does at the moments the event runner runs: its holder
/// dodges every move (`onInvulnerability`, `invulnerability.rs`).
pub(crate) const PHANTOM_FORCE_EVENTS: Hooks = Hooks {
    invulnerability: Some(Invulnerability {
        priority: 0,
        run: |_, _, _, _, _| Ok(Some(Reach::Dodged)),
    }),
    ..Hooks::NONE
};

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

/// Dig's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dig {}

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
