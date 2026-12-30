//! Uproar: an attack aimed at a foe at random that wakes everyone, and keeps everyone
//! awake while its user is locked into it for three turns.
//!
//! As each hit is about to land, its `onTryHit` wakes every sleeping Pokémon on the
//! field, `-curestatus|p2a: Snorlax|slp|[msg]`: the first slot of the target's side, then
//! the first of the other side, then the second of each. Once it has hit, its `self`
//! effect starts a condition on its user (`uproar`), as Showdown's `selfDrops` does,
//! saying `-start|p1a: Exploud|Uproar`; used again while it's there, it starts nothing.
//!
//! The condition lasts 3 turns, counting the one it starts in. While it's there:
//!
//! - its user is locked into Uproar (`onLockMove`, `options/lock.rs`), which takes no PP
//!   and says `[from] lockedmove`, at a foe picked at random each turn;
//! - no Pokémon falls asleep (`onAnySetStatus`, `status_guards.rs`): the attempt says
//!   `-fail|p2a: Snorlax|slp|[from] Uproar`, with `[msg]` for the condition's own holder,
//!   and stops quietly, so Rest and Spore say nothing more;
//! - at the end of each turn, in step 28 and sub-order 1 (`end_of_turn.rs`), once it has
//!   counted down, it says `-start|p1a: Exploud|Uproar|[upkeep]` (`onResidual`). If its
//!   holder has been hit by Throat Chop, it ends instead. If its holder's last move was
//!   Struggle, it's taken away without its end line, and still says `[upkeep]`, as
//!   Showdown's does.
//!
//! It ends saying `-end|p1a: Exploud|Uproar`. Baton Pass would pass it on, as Showdown's
//! has no `noCopy`, but a locked Pokémon can't use it.
//!
//! It also holds the state struct [`Uproar`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use serde::{Deserialize, Serialize};

use super::AttackHooks;
use crate::battle::Battle;
use crate::conditions::{At, ConditionHooks, ConditionResidual, Volatile};
use crate::effects::Hooks;
use crate::status_guards::{Refusal, Starting};
use crate::trace::Bearer;
use crate::{
    Arg, Effect, LineKind, Locked, MoveId, PokemonId, Position, StatusId, StepError, Tag,
    Visibility,
};

/// Its id, as the move's and the condition's.
const ID: &str = "uproar";

/// How many turns the condition lasts, counting the one it starts in.
const TURNS: u8 = 3;

fn id() -> MoveId {
    MoveId::new(ID).expect("Uproar is a move")
}

fn effect() -> Effect {
    Effect::Move(id())
}

pub(super) const HOOKS: AttackHooks = AttackHooks {
    try_hit: Some(|battle, _, target| {
        wake_everyone(battle, target);
        Ok(())
    }),
    self_hit: Some(start),
    ..AttackHooks::NONE
};

/// What the condition does at the moments the event runner runs: it locks its holder
/// into Uproar, and keeps anyone falling asleep.
pub(crate) const EVENTS: Hooks = Hooks {
    lock_move: Some(|_, _| Some(Locked::Move(id()))),
    any_set_status: Some(|battle, holder, attempt| {
        if attempt.what != Starting::Status(StatusId::Slp) {
            return Ok(None);
        }
        let mut args = vec![
            battle.pokemon_arg(attempt.target),
            Arg::Text("slp".into()),
            Arg::from_arg(Arg::BareEffect(effect())),
        ];
        if holder == Bearer::Pokemon(attempt.target) {
            args.push(Arg::Tag(Tag::Msg, None));
        }
        battle.add(LineKind::Fail, args);
        Ok(Some(Refusal::Quiet))
    }),
    ..Hooks::NONE
};

/// What the condition does beyond locking and keeping everyone awake: it lasts 3 turns,
/// says so at the end of each, and says so when it ends.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: Some(ConditionResidual {
        order: Some(28),
        sub_order: 1,
        run: Some(upkeep),
        unported: None,
    }),
    end: Some(|battle, bearer, _| {
        if let Bearer::Pokemon(holder) = bearer {
            let args = vec![battle.pokemon_arg(holder), Arg::BareEffect(effect())];
            battle.add(LineKind::VolatileEnd, args);
        }
    }),
    no_copy: false,
    visibility: Visibility::Log,
};

/// Wakes every sleeping Pokémon on the field, as Uproar's `onTryHit` does, going through
/// the slots of `target`'s side and the other side in turn.
fn wake_everyone(battle: &mut Battle<'_>, target: PokemonId) {
    let sides = [target.side, target.side.foe()];
    for slot in battle.state.slots().to_vec() {
        for side in sides {
            let Some(pokemon) = battle.state.at(Position::new(side, slot)) else {
                continue;
            };
            if battle.state.pokemon(pokemon).status() == Some(StatusId::Slp) {
                battle.cure_status(pokemon);
            }
        }
    }
}

/// Starts the condition on Uproar's user once it has hit, as its `self` effect does with
/// Showdown's `addVolatile`, unless it's there already.
///
/// # Errors
///
/// If an effect that would stop it returns one, or a tie between them can't be settled.
fn start(battle: &mut Battle<'_>, user: PokemonId) -> Result<(), StepError> {
    let pokemon = battle.state.pokemon(user);
    if pokemon.hp() == 0 || pokemon.volatiles().contains(ID) {
        return Ok(());
    }
    if battle.volatile_refused(user, ID, user, effect())?.is_some() {
        return Ok(());
    }
    battle.start_volatile(user, Volatile::Uproar(Uproar {}), Some(TURNS));
    battle.add_start(user, Arg::BareEffect(effect()));
    Ok(())
}

/// What the condition does at the end of the turn, once it has counted down, as
/// Showdown's `onResidual` for it.
#[allow(clippy::unnecessary_wraps, reason = "every handler has this signature")]
fn upkeep(battle: &mut Battle<'_>, bearer: Bearer) -> Result<(), StepError> {
    let Bearer::Pokemon(holder) = bearer else {
        return Ok(());
    };
    let pokemon = battle.state.pokemon(holder);
    if pokemon.volatiles().contains("throatchop") {
        battle.end_condition(At::Volatile(holder, ID));
        return Ok(());
    }
    if pokemon
        .last_move()
        .is_some_and(|last| last.as_str() == "struggle")
    {
        battle.remove_condition(At::Volatile(holder, ID));
    }
    let args = vec![
        battle.pokemon_arg(holder),
        Arg::BareEffect(effect()),
        Arg::Tag(Tag::Upkeep, None),
    ];
    battle.add(LineKind::VolatileStart, args);
    Ok(())
}

/// Uproar's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Uproar {}
