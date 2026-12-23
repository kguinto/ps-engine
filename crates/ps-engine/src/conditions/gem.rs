//! A gem's boost: a Pokémon that used up a gem, such as Normal Gem
//! (`effects/items/normalgem.rs`), has its attacks strengthened by 30% for the rest of
//! the turn, as Showdown's `gem` condition does (`damage/base_power.rs`). It goes at the
//! end of the turn, saying nothing.

use super::ConditionHooks;

/// What the condition does beyond strengthening attacks.
pub(crate) const HOOKS: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: None,
    end: None,
    no_copy: false,
    drag_out: None,
};
