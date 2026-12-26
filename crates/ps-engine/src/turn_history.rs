//! What a Pokémon keeps of what happened to it this turn and last ([`TurnHistory`]):
//! Showdown's `moveThisTurnResult`, `moveLastTurnResult`, `hurtThisTurn`,
//! `statsRaisedThisTurn` and `statsLoweredThisTurn`. One write changes them
//! (`update_turn_history`, in `state/writes/moves.rs`).
//!
//! How its move went is set as it uses one (`move_result.rs`), and by Mega Evolving,
//! which Showdown counts as a move that worked until the move itself is used
//! (`mega.rs`). Losing HP to anything but a few moves' own costs, such as Substitute's,
//! keeps the HP it was left with (`hp_loss.rs`), and a change to its stats that moved
//! any notes whether it asked to raise or lower any (`stat_changes.rs`).
//!
//! As each turn starts (`next_turn.rs`), how its move went becomes last turn's, and this
//! turn's goes back to none. The rest goes then too, unless this is the first turn,
//! as in Showdown's `endTurn`. It all goes as the Pokémon leaves the field, as
//! Showdown's `clearVolatile` and `switchIn` clear it.
//!
//! How many times it has been hit since it came in, which Rage Fist counts, is kept
//! apart ([`Pokemon::times_attacked`](crate::Pokemon::times_attacked)), since it isn't
//! for a turn.

use serde::{Deserialize, Serialize};

/// What a Pokémon keeps of what happened to it this turn and last.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnHistory {
    /// How its move this turn went: Showdown's `moveThisTurnResult`.
    pub move_this_turn: MoveResult,
    /// How its move last turn went: Showdown's `moveLastTurnResult`.
    pub move_last_turn: MoveResult,
    /// The HP it was left with the last time it lost any this turn: Showdown's
    /// `hurtThisTurn`, which Assurance asks.
    pub hurt: Option<u16>,
    /// Whether a change to its stats this turn asked to raise one: Showdown's
    /// `statsRaisedThisTurn`, which Alluring Voice and Burning Jealousy ask.
    pub stats_raised: bool,
    /// Whether a change to its stats this turn asked to lower one: Showdown's
    /// `statsLoweredThisTurn`, which Lash Out asks.
    pub stats_lowered: bool,
}

/// How a Pokémon's move went, as Showdown's `moveThisTurnResult` tells it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MoveResult {
    /// It hasn't finished using one: Showdown's `undefined`.
    #[default]
    None,
    /// It was kept from choosing one, as by having to recharge, or a move such as Bounce
    /// spent the turn charging, or reached none of its targets with nothing failing, as
    /// when Protect blocks it: Showdown's `null`. Stomping Tantrum isn't stronger after
    /// it.
    Skipped,
    /// It failed: it was stopped before it was used, as by sleep, missed, found its
    /// target immune or failed its own check: Showdown's `false`.
    Failed,
    /// It worked: an attack hit, even for no damage, or Mega Evolving, before the move:
    /// Showdown's `true`.
    Worked,
    /// A status move reached a target. Showdown counts it as worked or failed by what it
    /// did, which the engine doesn't work out yet, so Stomping Tantrum stops after it.
    StatusMoveReached,
}

impl MoveResult {
    /// Whether Showdown's value is truthy, which Metronome asks. A status move that
    /// reached a target counts as having worked, since Metronome's count only matters
    /// for attacks.
    #[must_use]
    pub const fn worked(self) -> bool {
        matches!(self, Self::Worked | Self::StatusMoveReached)
    }
}
