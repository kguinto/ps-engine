//! A gem's boost: a Pokémon that used up a gem, such as Normal Gem
//! (`effects/items/normalgem.rs`), has its attacks strengthened by 30% for the rest of
//! the turn, as Showdown's `gem` condition does, at priority 14 in the `BasePower`
//! event (`damage/base_power.rs`). It goes at the end of the turn, saying nothing.
//!
//! It also holds the state struct [`Gem`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use super::ConditionHooks;
use crate::Visibility;
use crate::arithmetic::Modifier;
use crate::effects::{BasePower, Hooks};
use serde::{Deserialize, Serialize};

/// What the condition does to its holder's attacks.
pub(crate) const EVENTS: Hooks = Hooks {
    base_power: Some(BasePower {
        priority: 14,
        run: |_, _, _, _| Ok(Some(Modifier::GEM)),
    }),
    ..Hooks::NONE
};

/// What the condition does beyond strengthening attacks.
pub(crate) const HOOKS: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: None,
    end: None,
    no_copy: false,
    // It has no line of its own.
    visibility: Visibility::Internal,
    drag_out: None,
};

/// A gem's boost's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gem {}
