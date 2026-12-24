//! A Choice item's lock: its holder can only use the move it first used with the item,
//! which the lock keeps (Showdown's `effectState.move`).
//!
//! Using a move with a Choice item starts it, as Showdown's `onModifyMove` for the item
//! does (`use_move.rs`). Showdown's lock refuses to start for a move that was bounced
//! back or Snatched; neither is ported. As each turn starts, every other move is
//! disabled, and the lock ends if the item isn't a Choice item any more or the Pokémon
//! doesn't know the move: Showdown's `onDisableMove`, in the `DisableMove` event
//! (`disable_move.rs`). It lasts until then, or until its holder leaves the field.
//!
//! Showdown neither disables the other moves nor refuses them when its holder is
//! `ignoringItem`, which Klutz, Embargo and Magic Room cause. Once one of those is
//! ported, the `DisableMove` handler here and the check before a move need the same
//! test, or the lock will hold when it shouldn't.
//!
//! It also holds the state struct [`ChoiceLock`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use super::{At, ConditionHooks};
use crate::disable_move::disable_each;
use crate::effects::Hooks;
use crate::{MoveId, Visibility};
use serde::{Deserialize, Serialize};

/// What the condition does at the moments the event runner runs: as each turn starts,
/// it disables every move but the one it holds, or ends if its holder's item isn't a
/// Choice item any more or its holder doesn't know the move.
pub(crate) const EVENTS: Hooks = Hooks {
    disable_move: Some(|battle, _, pokemon, disabled| {
        let holder = battle.state.pokemon(pokemon);
        let Some(locked) = holder
            .volatiles()
            .get::<ChoiceLock>()
            .map(|lock| lock.move_id)
        else {
            return Ok(());
        };
        let choice = holder
            .item()
            .is_some_and(|item| battle.patch.items[item.as_str()].is_choice == Some(true));
        if !choice || !holder.moves().iter().any(|slot| slot.id == locked) {
            battle.remove_condition(At::Volatile(pokemon, "choicelock"));
            return Ok(());
        }
        disable_each(battle, pokemon, disabled, |id| id != locked);
        Ok(())
    }),
    ..Hooks::NONE
};

/// What the condition does beyond disabling moves.
pub(crate) const HOOKS: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: None,
    end: None,
    no_copy: true,
    // It has no line of its own.
    visibility: Visibility::Internal,
    drag_out: None,
};

/// The Choice lock's state: the move its holder is locked into, which Showdown keeps
/// as `effectState.move`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChoiceLock {
    /// The move.
    #[serde(rename = "move")]
    pub move_id: MoveId,
}
