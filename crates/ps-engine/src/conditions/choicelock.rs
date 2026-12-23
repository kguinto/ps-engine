//! A Choice item's lock: its holder can only use the move it first used with the item,
//! which the lock keeps (Showdown's `effectState.move`).
//!
//! Using a move with a Choice item starts it, as Showdown's `onModifyMove` for the item
//! does (`use_move.rs`). Showdown's lock refuses to start for a move that was bounced
//! back or Snatched; neither is ported. As each turn starts, every other move is
//! disabled, and the lock ends if the item isn't a Choice item any more or the Pokémon
//! doesn't know the move (`next_turn.rs`). It lasts until then, or until its holder
//! leaves the field.

use super::ConditionHooks;

/// What the condition does beyond disabling moves.
pub(crate) const HOOKS: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: None,
    end: None,
    no_copy: true,
    drag_out: None,
};
