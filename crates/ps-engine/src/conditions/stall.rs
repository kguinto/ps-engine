//! The Protect counter, Showdown's `stall`: using moves of the Protect family, such as
//! Protect, Endure or Quick Guard, in a row makes the next one less likely to work.
//!
//! A move of the Protect family that works starts it, with odds of 1 in 3 against the
//! next (`moves/protect.rs`). Started again while it's there, the odds triple, up to 1
//! in 729, and it lasts 2 turns again. It lasts 2 turns, this one included, counting
//! down at the end of each, so it's gone if a turn passes without one. Before such a
//! move, its user rolls against the odds (`t3:p1a:protect:works`); if the roll fails,
//! the counter goes and the move fails. Quick Guard and Wide Guard don't roll, but start
//! the counter or lengthen its odds all the same (`moves/side_guard.rs`).
//!
//! It also holds the state struct [`Stall`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use super::ConditionHooks;
use crate::Visibility;
use crate::battle::Battle;
use crate::conditions::{At, Volatile};
use crate::{EffectMoment, Moment, MoveId, PokemonId, Question, RollId, StepError};
use serde::{Deserialize, Serialize};

/// What the condition does beyond the odds: it lasts a number of turns.
pub(crate) const HOOKS: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: None,
    end: None,
    no_copy: false,
    // It has no line of its own.
    visibility: Visibility::Internal,
};

/// How many turns it lasts, this one included.
pub(crate) const TURNS: u8 = 2;

/// The odds against the next move working, at most.
pub(crate) const MAX: u16 = 729;

/// Whether a move of the Protect family can work, as its `onPrepareHit`: only if
/// someone still has to act this turn, and then, if its user used one last time,
/// against the counter's odds. A failed roll ends the counter.
///
/// # Errors
///
/// If the roll can't be made.
pub(crate) fn works(
    battle: &mut Battle<'_>,
    user: PokemonId,
    id: MoveId,
    occurrence: u8,
) -> Result<bool, StepError> {
    if !battle.will_act() {
        return Ok(false);
    }
    let Some(&Stall { counter }) = battle.state.pokemon(user).volatiles().get::<Stall>() else {
        return Ok(true);
    };
    let position = battle
        .state
        .position(user)
        .expect("its user is on the field");
    let name = RollId {
        turn: battle.state.turn(),
        moment: Moment::Effect(EffectMoment {
            user: position,
            effect: crate::Effect::Move(id).name(),
            target: None,
            hit: None,
            stage: None,
        }),
        occurrence,
        question: Question::Works,
    };
    let works = battle.dice.chance(name, 1, u32::from(counter))?;
    if !works {
        battle.remove_condition(At::Volatile(user, "stall"));
    }
    Ok(works)
}

impl Battle<'_> {
    /// Starts the counter after a move of the Protect family worked, or makes its odds
    /// longer if it's there.
    pub(crate) fn add_stall(&mut self, user: PokemonId) {
        match self.state.pokemon(user).volatiles().get::<Stall>() {
            None => self.start_volatile(user, Volatile::Stall(Stall { counter: 3 }), Some(TURNS)),
            Some(&Stall { counter }) => {
                let counter = if counter < MAX { counter * 3 } else { counter };
                self.restart_volatile(user, Volatile::Stall(Stall { counter }), Some(TURNS));
            }
        }
    }
}

/// The state kept for moves of the Protect family used in a row: the odds against the
/// next one working, as Showdown's `effectState.counter`. It works 1 time in `counter`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Stall {
    /// 3 after one use, tripled with each use after, up to 729.
    pub counter: u16,
}
