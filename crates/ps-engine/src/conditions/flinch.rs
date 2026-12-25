//! Flinching: a Pokémon hit by a move that makes it flinch can't move this turn.
//!
//! A move's side effect starts it (`side_effects.rs`), and it stops its holder's move:
//! `cant|p1a: Snorlax|flinch`, Showdown's `onBeforeMove` at priority 8, after sleep's
//! (`move_checks.rs`). It lasts until the end of the turn, when it goes, saying nothing.
//!
//! It also holds the state struct [`Flinch`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use super::ConditionHooks;
use crate::effects::Hooks;
use crate::move_checks::BeforeMove;
use crate::{Arg, Visibility};
use serde::{Deserialize, Serialize};

/// What the condition does beyond stopping a move.
pub(crate) const HOOKS: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: None,
    end: None,
    no_copy: false,
    visibility: Visibility::Log,
    drag_out: None,
};

/// What the condition does at the moments the event runner runs: it stops its holder's
/// move (`onBeforeMove`, priority 8).
pub(crate) const EVENTS: Hooks = Hooks {
    before_move: Some(BeforeMove {
        priority: 8,
        run: |battle, _, user, _| {
            battle.add_cant(user, Arg::Text("flinch".into()));
            Ok(false)
        },
    }),
    ..Hooks::NONE
};

/// Flinching's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Flinch {}
