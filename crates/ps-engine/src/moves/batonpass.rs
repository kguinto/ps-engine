//! Baton Pass: its user switches out, and the Pokémon that comes in gets its stat stages
//! and the conditions on it that can be passed on.
//!
//! It fails, `-fail|p1a: Espeon` with `[still]` on the move line, if its user's side has
//! no one to bring in. Showdown also fails it for a Pokémon in Commander's mouth, which
//! isn't ported, so none can be on the field.
//!
//! Otherwise it marks its user to switch out (`self_switch.rs`). Its `self` effect sets
//! Showdown's `skipPursuit`, so unlike U-turn's there's no chance for Pursuit, and no
//! check for waiting effects, before the turn stops for its player to choose. The
//! Pokémon chosen gets the stat stages and conditions as it comes in
//! (`conditions/lifecycle.rs`, `copy_volatiles`; `send_out.rs`).

use super::MoveHooks;
use crate::MoveId;

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| {
        if !battle.can_bring_in(user.side) {
            return Ok(false);
        }
        battle.switch_out(
            user,
            MoveId::new("batonpass").expect("Baton Pass is a move"),
        );
        Ok(true)
    },
};
