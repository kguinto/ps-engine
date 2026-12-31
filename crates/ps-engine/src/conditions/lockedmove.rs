//! The rampage of Outrage and the moves like it: Showdown's `lockedmove` condition, which
//! locks its holder into the move for 2 or 3 turns, then leaves it confused.
//!
//! Once one of those moves has hit, its `self` effect starts the condition on its user
//! (`moves/rampage.rs`, run as Showdown's `selfDrops`), keeping the move and saying
//! nothing. Showdown keeps two counts on it:
//!
//! - `duration`, the turns it has left, which starts at 2 and counts down at the end of
//!   each turn, as every condition's does;
//! - `trueDuration`, how many turns the rampage is meant to last, counting the one it
//!   starts in: 2 or 3, each as likely, rolled as it starts (`t3:p1a:lockedmove:turns`,
//!   named after its holder's position). It too counts down at the end of each turn,
//!   in the condition's own `onResidual`.
//!
//! Hitting again while it's there starts it again (`onRestart`): if 2 or more turns of
//! the rampage are left, `duration` goes back to 2. After each of its holder's moves
//! (`onAfterMove`, `after_move.rs`), if `duration` is 1, the condition ends. A rampage
//! that keeps hitting so ends on its last turn. One whose move missed, was blocked by
//! Protect or failed isn't started again, so it ends after that move, a turn early if
//! it was meant to last 3.
//!
//! As it ends, Showdown's `onEnd` confuses its holder if at most 1 turn of the rampage was
//! left: `-start|p1a: Dragonite|confusion|[fatigue]` (`conditions/confusion.rs`). So
//! cutting a 3-turn rampage short on its second turn leaves its holder unconfused, but a
//! miss on the last turn still confuses it. The confusion comes from the condition, with
//! its holder as the source: Own Tempo, Misty Terrain and being confused already keep it
//! off quietly, and Safeguard doesn't, as it only guards against foes.
//!
//! The end comes either after a move, as above, or at the end of a turn in which its
//! holder didn't get to move, as when paralysis or a flinch stopped it, when `duration`
//! runs out; that end can roll, so it runs once the condition is gone
//! ([`Volatile::ran_out`]). At the end of a turn its holder is asleep, the condition is
//! taken away instead, with no end and no confusion. Leaving the field takes it away
//! too.
//!
//! While it's there, its holder is locked into the move (`onLockMove`,
//! `options/lock.rs`): the move takes no PP, says `[from] lockedmove`, and is aimed at a
//! foe at random each turn. Protect's `onTryHit` takes the condition away if `duration`
//! is still 2 there ([`reset_by_protect`]), which only a second use of the move in the
//! same turn could meet.
//!
//! It also holds the state struct [`LockedMove`], which the matching variant of
//! [`Volatile`] wraps.

use serde::{Deserialize, Serialize};

use super::{At, ConditionHooks, ConditionResidual, Volatile};
use crate::after_move::AfterMove;
use crate::battle::Battle;
use crate::effects::Hooks;
use crate::trace::Bearer;
use crate::{
    ConditionId, Effect, EffectMoment, Locked, Moment, MoveId, PokemonId, Question, RollId,
    RollValue, StatusId, StepError, Visibility,
};

/// Its id.
pub(crate) const ID: &str = "lockedmove";

/// The turns it has left as it starts, and as it's started again.
const DURATION: u8 = 2;

/// How many turns a rampage may last, counting the one it starts in, each as likely.
const TURNS: [u8; 2] = [2, 3];

/// The condition, as an effect.
pub(crate) fn effect() -> Effect {
    Effect::Condition(ConditionId::new(ID).expect("a condition"))
}

/// What the condition does at the moments the event runner runs: it locks its holder
/// into its move, and may end after its holder's move.
pub(crate) const EVENTS: Hooks = Hooks {
    lock_move: Some(|state, pokemon| {
        let locked = state.pokemon(pokemon).volatiles().get::<LockedMove>()?;
        Some(Locked::Move(locked.move_id))
    }),
    after_move: Some(AfterMove {
        priority: 0,
        run: |battle, user, _| {
            let duration = battle
                .state
                .pokemon(user)
                .volatiles()
                .find(ID)
                .and_then(super::EffectState::duration);
            if duration == Some(1) {
                end(battle, user)?;
            }
            Ok(())
        },
    }),
    ..Hooks::NONE
};

/// What the condition does beyond locking: it lasts 2 turns at a time, and counts the
/// rampage down at the end of each turn, after the other effects with an order. Its end
/// isn't here, as it can roll ([`end`], [`Volatile::ran_out`]).
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: Some(ConditionResidual {
        order: None,
        sub_order: 2,
        run: Some(residual),
        unported: None,
    }),
    end: None,
    no_copy: false,
    visibility: Visibility::Internal,
};

/// Starts the condition on a rampaging move's user once the move has hit, as Showdown's
/// `addVolatile('lockedmove')` from the move's `self` effect, or starts it again if it's
/// there.
///
/// # Errors
///
/// If the roll for the rampage's length can't be made, or an effect that would stop it
/// returns one.
pub(crate) fn start(battle: &mut Battle<'_>, user: PokemonId, id: MoveId) -> Result<(), StepError> {
    let pokemon = battle.state.pokemon(user);
    if pokemon.hp() == 0 {
        return Ok(());
    }
    if let Some(entry) = pokemon.volatiles().entry::<LockedMove>() {
        let Volatile::LockedMove(locked) = entry.condition().clone() else {
            unreachable!("the entry is this condition");
        };
        if locked.true_duration >= DURATION {
            battle.restart_volatile(user, Volatile::LockedMove(locked), Some(DURATION));
        }
        return Ok(());
    }
    if battle
        .volatile_refused(user, ID, user, Effect::Move(id))?
        .is_some()
    {
        return Ok(());
    }
    let locked = LockedMove {
        move_id: id,
        true_duration: 0,
    };
    battle.start_volatile(user, Volatile::LockedMove(locked), Some(DURATION));
    let position = battle
        .state
        .position(user)
        .expect("a Pokémon whose move hit is on the field");
    let name = effect().name();
    let occurrence = battle.count_use(position, name);
    let roll = RollId {
        turn: battle.state.turn(),
        moment: Moment::Effect(EffectMoment {
            user: position,
            effect: name,
            target: None,
            hit: None,
            stage: None,
        }),
        occurrence,
        question: Question::Turns,
    };
    let RollValue::Number(true_duration) =
        battle.dice.sample(roll, &TURNS.map(RollValue::Number))?
    else {
        unreachable!("only numbers are listed");
    };
    battle.update_volatile(user, ID, |volatile| {
        if let Volatile::LockedMove(locked) = volatile {
            locked.true_duration = true_duration;
        }
    });
    Ok(())
}

/// Takes the condition away from a move's user that Protect blocked if it has 2 turns
/// left, with no end, as Protect's `onTryHit` does.
pub(crate) fn reset_by_protect(battle: &mut Battle<'_>, user: PokemonId) {
    let duration = battle
        .state
        .pokemon(user)
        .volatiles()
        .find(ID)
        .and_then(super::EffectState::duration);
    if duration == Some(DURATION) {
        battle.remove_condition(At::Volatile(user, ID));
    }
}

/// What the condition does at the end of the turn, once it has counted down, as
/// Showdown's `onResidual` for it: it's taken away from a sleeping holder, with no end,
/// and otherwise counts the rampage down.
#[allow(clippy::unnecessary_wraps, reason = "every handler has this signature")]
fn residual(battle: &mut Battle<'_>, bearer: Bearer) -> Result<(), StepError> {
    let Bearer::Pokemon(holder) = bearer else {
        return Ok(());
    };
    if battle.state.pokemon(holder).status() == Some(StatusId::Slp) {
        battle.remove_condition(At::Volatile(holder, ID));
        return Ok(());
    }
    battle.update_volatile(holder, ID, |volatile| {
        if let Volatile::LockedMove(locked) = volatile {
            locked.true_duration = locked.true_duration.saturating_sub(1);
        }
    });
    Ok(())
}

/// Ends the condition after its holder's move, as Showdown's `removeVolatile` in its
/// `onAfterMove`, then does what its `onEnd` does.
fn end(battle: &mut Battle<'_>, holder: PokemonId) -> Result<(), StepError> {
    let Some(locked) = battle
        .state
        .pokemon(holder)
        .volatiles()
        .get::<LockedMove>()
        .copied()
    else {
        return Ok(());
    };
    battle.end_condition(At::Volatile(holder, ID));
    ended(battle, holder, locked)
}

/// What the condition does once it has ended, as Showdown's `onEnd`: confuses its holder
/// if at most 1 turn of the rampage was left.
///
/// # Errors
///
/// If the roll for the confusion's length can't be made, or an effect that would keep
/// the confusion off returns one.
pub(crate) fn ended(
    battle: &mut Battle<'_>,
    holder: PokemonId,
    locked: LockedMove,
) -> Result<(), StepError> {
    if locked.true_duration > 1 {
        return Ok(());
    }
    super::confusion::try_start(battle, holder, holder, effect())?;
    Ok(())
}

/// The rampage's state: the move it locks its holder into, and how many more turns it's
/// meant to last.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct LockedMove {
    /// The move: Showdown's `effectState.move`.
    #[serde(rename = "move")]
    pub move_id: MoveId,
    /// How many turns of the rampage are left, counting this one: Showdown's
    /// `trueDuration`.
    pub true_duration: u8,
}
