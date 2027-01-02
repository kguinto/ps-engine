//! How a Pokémon's move went, as a move is used (`use_move.rs`): Showdown's
//! `moveThisTurnResult`, kept as a [`MoveResult`] (`turn_history.rs`), which becomes last
//! turn's as the next starts (`next_turn.rs`), for Stomping Tantrum and Metronome.
//!
//! A move counts as failed from when its user starts to use it, so one stopped before
//! it's used, as by sleep, a flinch, confusion or paralysis (`move_checks.rs`), one with
//! no PP or no target, one Damp stops, and one that fails its own check, as Rest's, or
//! isn't ready to hit, as Protect used again, failed. Recharging, and a move such as
//! Bounce spending the turn charging, are skipped instead (Showdown's `null`).
//!
//! Once the steps of a hit are done (`hit_steps.rs`), a move that reached none of its
//! targets failed if any step said so for one, by a miss, a dodge or an immunity, and is
//! skipped if not, as when Protect blocked it, whose `onTryHit` gives Showdown's
//! `NOT_FAIL`. An attack that reached a target worked if its first hit affected one
//! (`attack.rs`), and failed if not. A move that does something instead of hitting, as
//! Future Sight does, worked unless that failed. A status move whose own check that it
//! can hit (`onTryHit`) says no failed, even when the check says why itself and gives
//! `NOT_FAIL`, as a second Substitute does: Showdown's `spreadMoveHit` turns any such
//! answer into `false`, unlike Protect's `NOT_FAIL`, which comes from a condition
//! through the `TryHit` event (`try_hit.rs`). One that reached a target otherwise
//! worked if it counted as hitting any of them, by doing something to one or by a
//! substitute stopping it, and failed if not (`status_move.rs`): one that failed at every
//! target failed, whether it said so or failed quietly, as Rest does when Sweet Veil stops
//! its sleep, since Showdown's `runMoveEffects` turns `null` into `false` for a target.
//! That holds unless a move it called set the result first, as Showdown's `useMove`
//! keeps that (`reach.rs`).

use crate::battle::Battle;
use crate::{MoveResult, PokemonId};

/// A Pokémon starts using a move, which counts as failed until it gets further.
pub(crate) fn begin(battle: &mut Battle<'_>, user: PokemonId) {
    battle.write_move_result(user, MoveResult::Failed);
}

/// The move has got as far as it will: it went as `result` says.
pub(crate) fn finish(battle: &mut Battle<'_>, user: PokemonId, result: MoveResult) {
    battle.write_move_result(user, result);
}

/// How a move that reached none of its targets went: it failed if a step failed at any
/// of them, and is skipped if not, as when Protect blocked it.
pub(crate) const fn reached_none(failed_somewhere: bool) -> MoveResult {
    if failed_somewhere {
        MoveResult::Failed
    } else {
        MoveResult::Skipped
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reaching_nobody_fails_only_if_a_step_failed() {
        assert_eq!(reached_none(true), MoveResult::Failed);
        assert_eq!(reached_none(false), MoveResult::Skipped);
    }
}
