//! Round: an attack that moves up the next Pokémon to use Round this turn, and has
//! twice the power when it was moved up by one.
//!
//! Its `onTry`, once the log says it was used, looks through the moves still to come in
//! the queue's order, foes' included, and moves the first Round there to act next, from
//! this one (`prioritized.rs`). That Round's `move` line ends `[from] move: Round`, and
//! its `basePowerCallback` doubles its power, as it comes from Round. It never stops the
//! move.

use super::AttackHooks;
use crate::MoveId;

/// Round's id.
fn id() -> MoveId {
    MoveId::new("round").expect("a move")
}

pub(super) const HOOKS: AttackHooks = AttackHooks {
    power: Some(|_, hit| {
        let base = hit.usable.data.base_power;
        Ok(if hit.usable.source == Some(id()) {
            base * 2
        } else {
            base
        })
    }),
    try_use: Some(|battle, _| {
        battle.move_up_first_using(id(), id());
        None
    }),
    ..AttackHooks::NONE
};
