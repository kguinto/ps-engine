//! Whether a Pokémon's move worked, and Metronome's count of the same move used again,
//! as a move is used (`use_move.rs`).
//!
//! Showdown keeps whether a Pokémon's move this turn worked (`moveThisTurnResult`), and
//! keeps it as last turn's at the start of the next (`moveLastTurnResult`, rolled over in
//! `Pokemon::end_turn_on_field`). Only whether it's truthy matters to what's ported, so
//! the engine keeps a yes or no. A move counts as not working from when its user starts
//! to use it, so one stopped before it's used, as by sleep, a flinch, confusion or
//! paralysis (`move_checks.rs`), or by its own check, as Rest's, didn't work, and as having
//! worked once it reaches a target. One that reaches none, as one Protect blocks, didn't
//! work either: Showdown gives it `null`. Showdown is finer for a status move that fails
//! after reaching its target, but only Metronome asks, and its count only matters for an
//! attack.
//!
//! Metronome counts at Showdown's `TryMove`, after the `move` line and before the steps
//! that decide which targets the move reaches (`conditions/metronome.rs`).

use crate::PokemonId;
use crate::battle::Battle;
use crate::conditions::metronome;
use crate::moves::Usable;

/// A Pokémon starts using a move, which hasn't worked yet.
pub(crate) fn begin(battle: &mut Battle<'_>, user: PokemonId) {
    battle.state.pokemon_mut(user).set_move_worked(false);
}

/// Showdown's `TryMove` for the move: only Metronome's condition is ported.
pub(crate) fn try_move(battle: &mut Battle<'_>, user: PokemonId, usable: &Usable) {
    metronome::try_move(battle, user, usable);
}

/// The move has reached its targets, or none: it worked if it reached any.
pub(crate) fn finish(battle: &mut Battle<'_>, user: PokemonId, reached_any: bool) {
    battle.state.pokemon_mut(user).set_move_worked(reached_any);
}
