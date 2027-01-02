//! Copycat: uses the move used last in the battle, by anyone, itself included.
//!
//! On hitting its user, its `onHit` reads the battle's last move (`last_move.rs`). With
//! none yet it does nothing, and the log doesn't say it failed. A move marked
//! `failcopycat`, as Protect and Copycat itself are, fails it: `-fail|p1a: Lopunny`, and
//! `[still]`. Otherwise the move is used from inside Copycat (`called_move.rs`), aimed as
//! a move chosen with no target is, and its `move` line ends `[from] move: Copycat`. That
//! move, not Copycat, then becomes the battle's last move.

use crate::moves::HitOutcome;
use ps_data::MoveFlag;

use super::MoveHooks;
use crate::MoveId;
use crate::called_move;

/// Copycat's id.
fn id() -> MoveId {
    MoveId::new("copycat").expect("a move")
}

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| {
        let Some(last) = battle.state.last_move else {
            // Showdown's `onHit` gives `undefined`, which counts as working.
            return Ok(HitOutcome::Did);
        };
        if battle.patch.moves[last.as_str()]
            .flags
            .contains(&MoveFlag::Failcopycat)
        {
            return Ok(HitOutcome::Failed);
        }
        called_move::use_from(battle, user, last, id())?;
        Ok(HitOutcome::Did)
    },
};
