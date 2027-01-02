//! Baton Pass: its user switches out, and the Pokémon that comes in gets its stat stages
//! and the conditions on it that can be passed on.
//!
//! It fails, `-fail|p1a: Espeon` with `[still]` on the move line, if its user's side has
//! no one to bring in, or if its user is a Dondozo with a Tatsugiri inside its mouth
//! through Commander (`conditions/commanding.rs`).
//!
//! Otherwise it marks its user to switch out (`self_switch.rs`). Its `self` effect sets
//! Showdown's `skipPursuit`, so unlike U-turn's there's no chance for Pursuit, and no
//! check for waiting effects, before the turn stops for its player to choose. The
//! Pokémon chosen gets the stat stages and conditions as it comes in
//! (`conditions/copy_volatiles.rs`; `send_out.rs`).

use super::MoveHooks;
use crate::MoveId;
use crate::conditions::commanding;
use crate::moves::HitOutcome;

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| {
        if !battle.can_bring_in(user.side) || commanding::commander_of(battle, user).is_some() {
            return Ok(HitOutcome::Failed);
        }
        battle.switch_out(
            user,
            MoveId::new("batonpass").expect("Baton Pass is a move"),
        );
        Ok(HitOutcome::Did)
    },
};
