//! Moves that do something of their own before anything else in the turn, Counter and
//! Mirror Coat: Showdown's `beforeTurnCallback` and its `beforeTurnMove` action.
//!
//! When choices are made, Showdown gives each such move an action of its own, which goes
//! just after the turn's first event, before switches, Mega Evolutions and every move.
//! The actions go fastest first by Speed. Two at the same Speed are tied, but the order
//! can't change anything: each only starts a condition on its user, which says nothing,
//! and the check for waiting effects after each finds nothing new to act, since the one
//! after the turn's first event has just run. So the engine doesn't roll for it, and the
//! harness has no name for it.
//!
//! Each runs the move's hook (`moves/counter.rs`) if its user is on the field and hasn't
//! fainted, then checks for waiting effects (`Update`), as after any action, named after
//! its user's position (`t1:after-p1a:effect-order`).

use crate::battle::Battle;
use crate::moves::counter;
use crate::use_move::{Chosen, MoveAction};
use crate::{Moment, StepError, speed};

/// Runs the hooks of the moves chosen that have one, fastest first, each followed by a
/// check for waiting effects.
///
/// # Errors
///
/// If a waiting effect needs something that isn't ported.
pub(crate) fn run(battle: &mut Battle<'_>, actions: &[MoveAction]) -> Result<(), StepError> {
    let mut chosen = Vec::new();
    for action in actions {
        if let Chosen::Move(id) = action.id
            && counter::acts_before_turn(id)
        {
            let speed = speed::action_speed(battle, action.user)?;
            chosen.push((speed, action.user, id));
        }
    }
    // Stable, so a tie keeps the order the moves were chosen in.
    chosen.sort_by_key(|&(speed, _, _)| -speed);
    for (_, user, id) in chosen {
        let Some(at) = battle.state.position(user) else {
            continue;
        };
        if battle.fainted(user) {
            continue;
        }
        battle.moment = Moment::After(at);
        counter::before_turn(battle, user, id);
        battle.check_waiting()?;
    }
    Ok(())
}
