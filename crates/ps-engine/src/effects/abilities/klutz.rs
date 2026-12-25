//! Klutz: its holder ignores its item.
//!
//! What ignoring an item means is Showdown's `ignoringItem`, in `ignored_items.rs`: the
//! item's handlers are left out of most events, and checks made in place, as Iron Ball
//! grounding its holder, don't see it. Klutz itself has no code for that.
//!
//! Its own handler is `onStart`, at `onSwitchInPriority` 1, which tells the item it has
//! ended (Showdown's `singleEvent('End')`). Showdown leaves an ignored item out of its
//! own `End` too, so that does nothing; the handler is kept, doing nothing, because it
//! still takes its place among the effects that act as Pokémon come in.

use crate::effects::{Hook, Hooks};

pub(super) const HOOKS: Hooks = Hooks {
    switch_in: Some(Hook {
        priority: 1,
        run: |_, _| Ok(()),
    }),
    ..Hooks::NONE
};
