//! Tailwind: doubles the Speed of its user's side for 4 turns, this one included.
//!
//! It's an effect on the side (`speed.rs` doubles Speed under it). It fails if the side
//! already has it. It counts down in step 26 of the end of the turn.

use super::MoveHooks;
use crate::{Arg, Effect, LineKind, MoveId};

/// How many turns it lasts.
const TURNS: u8 = 4;

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_hit: None,
    hit: |battle, user, _| {
        let id = MoveId::new("tailwind").expect("Tailwind is a move");
        let side = battle.state.side_mut(user.side);
        if side.conditions.contains_key(&id) {
            return Ok(false);
        }
        side.conditions.insert(id, TURNS);
        let args = vec![Arg::Side(user.side), Arg::Effect(Effect::Move(id))];
        battle.add(LineKind::SideStart, args);
        Ok(true)
    },
};
