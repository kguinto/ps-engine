//! Payback: twice as strong against a target that has already moved this turn, as its
//! `basePowerCallback` works out, but not against one that came in this turn.
//!
//! Showdown's `newlySwitched` holds from coming in to the start of the next turn, where
//! `activeTurns` is counted, so a Pokémon on the field with no turns counted came in
//! this turn (as for Helping Hand, `moves/helpinghand.rs`).

use super::AttackHooks;

pub(super) const HOOKS: AttackHooks = AttackHooks {
    power: Some(|battle, hit| {
        let base = hit.usable.data.base_power;
        let came_in = battle.state.pokemon(hit.target).active_turns() == 0;
        Ok(if came_in || battle.will_move(hit.target) {
            base
        } else {
            base * 2
        })
    }),
    ..AttackHooks::NONE
};
