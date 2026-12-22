//! Tailwind: doubles the Speed of its user's side for 4 turns, this one included.
//!
//! It's an effect on the side (`speed.rs` doubles Speed under it). It fails if the side
//! already has it. It counts down in step 26 of the end of the turn.

use super::MoveHooks;
use crate::trace::HolderId;
use crate::{Arg, Effect, LineKind, MoveId, Remaining};

/// How many turns it lasts.
const TURNS: u8 = 4;

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_hit: None,
    hit: |battle, user, _| {
        let id = MoveId::new("tailwind").expect("Tailwind is a move");
        if battle.state.side(user.side).conditions.contains_key(&id) {
            return Ok(false);
        }
        let on = HolderId::Side(user.side);
        battle.set_condition(on, Effect::Move(id).name(), Remaining::Turns(TURNS));
        let args = vec![Arg::Side(user.side), Arg::Effect(Effect::Move(id))];
        battle.add(LineKind::SideStart, args);
        Ok(true)
    },
};
