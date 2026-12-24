//! The `LockMove` event: what a Pokémon is locked into, which is all it can do this turn,
//! as Showdown's `getLockedMove` asks it with `priorityEvent('LockMove')`.
//!
//! [`locked_move`] is the one place that answers it. The request offers a locked
//! Pokémon only what it's locked into (`ask.rs`), choosing its first move chooses that
//! (`turn_choice.rs`), it's trapped openly (`restrictions.rs`), and the move it's locked into
//! takes no PP and says `[from] lockedmove` (`use_move.rs`). A new lock, such as
//! Outrage's `lockedmove`, adds an `onLockMove` handler to its condition's hook table
//! ([`Hooks::lock_move`]); none of those places changes.
//!
//! The event runner (`event_runner.rs`) collects the handlers as Showdown's
//! `findEventHandlers` does: the Pokémon's own `onLockMove` (its status, conditions and
//! slot's conditions), its side's conditions' and the field's. Only conditions on a
//! Pokémon answer in Champions, `mustrecharge` and `twoturnmove`
//! (`recharge.rs`, `two_turn.rs`); no ability or item has an `onLockMove`, and no effect
//! has an `onAllyLockMove`, `onFoeLockMove`, `onSourceLockMove` or `onAnyLockMove`, so
//! they aren't asked. That keeps the event to the state alone, so a request can ask it.
//!
//! The first handler to answer gives the lock ([`event_runner::first_answer`]). Showdown
//! doesn't shuffle the handlers of a `priorityEvent`, so a tie, such as two conditions on
//! one Pokémon, goes by the order they started, and needs no roll.
//!
//! Showdown's `getSemiLockedMove`, asked alongside it, has no handler in Champions.

use crate::effects::Hooks;
use crate::event_runner;
use crate::{BattleState, Handler, Locked, PokemonId};

/// What a Pokémon is locked into, if anything: Showdown's `getLockedMove`.
pub(crate) fn locked_move(state: &BattleState, pokemon: PokemonId) -> Option<Locked> {
    let hook = |hooks: &Hooks| hooks.lock_move.map(|run| (0, run));
    let mut found = event_runner::conditions_on_pokemon(state, pokemon, Handler::LockMove, hook);
    found.extend(event_runner::on_side(
        state,
        pokemon.side,
        Handler::LockMove,
        hook,
    ));
    found.extend(event_runner::on_field(state, Handler::LockMove, hook));
    event_runner::first_answer(found, |handler| (handler.hook)(state, pokemon))
}
