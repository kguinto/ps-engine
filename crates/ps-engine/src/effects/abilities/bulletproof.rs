//! Bulletproof: keeps ball and bomb moves, such as Shadow Ball and Sludge Bomb (the
//! `bullet` flag), off its holder.
//!
//! Showdown's `onTryHit`, before type immunity (`try_hit.rs`), saying
//! `-immune|p2a: Chesnaught|[from] ability: Bulletproof`. Unlike Soundproof's, it doesn't
//! leave out a move its holder aims at itself, but no such move has the flag. Mold
//! Breaker's moves ignore it (`broken_abilities.rs`).

use ps_data::MoveFlag;

use crate::effects::Hooks;
use crate::try_hit::TryHit;

pub(super) const HOOKS: Hooks = Hooks {
    try_hit: Some(TryHit {
        priority: 0,
        run: |battle, _, at| {
            if !at.usable.data.flags.contains(&MoveFlag::Bullet) {
                return Ok(true);
            }
            Ok(super::keep_off(battle, at.target, "bulletproof"))
        },
    }),
    ..Hooks::NONE
};
