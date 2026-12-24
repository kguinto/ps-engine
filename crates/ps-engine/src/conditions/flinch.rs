//! Flinching: a Pokémon hit by a move that makes it flinch can't move this turn.
//!
//! A move's side effect starts it (`side_effects.rs`), and it stops its holder's move
//! before anything else can (`use_move.rs`). It lasts until the end of the turn, when it
//! goes, saying nothing.
//!
//! It also holds the state struct [`Flinch`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use super::ConditionHooks;
use crate::Visibility;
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

/// Flinching's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Flinch {}
