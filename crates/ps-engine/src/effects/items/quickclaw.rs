//! Quick Claw: sometimes lets its holder move before others with the same priority.
//!
//! Its `onFractionalPriority`, with priority -2 (after Stall's and Quick Draw's), rolls 1
//! in 5 for every move as choices are made (`move_priority.rs`), and says so when it
//! works, before the turn's first line. Showdown rolls only if the fraction so far is at
//! most 0, which it is unless Quick Draw raised it: the event starts from 0, not the
//! move's priority. It rolls again for a move Instruct adds (`moves/instruct.rs`), the
//! second roll in the turn named `#2`. Its check for Mycelium Might is left out: that
//! ability isn't ported, so a battle with it stops as it comes in.

use crate::effects::Hooks;
use crate::move_priority::{self, FractionalPriority};
use crate::{Effect, ItemId};

pub(super) const HOOKS: Hooks = Hooks {
    fractional_priority: Some(FractionalPriority {
        priority: -2,
        run: |battle, holder, _, fraction| {
            if fraction > 0 {
                return Ok(None);
            }
            let quick_claw = Effect::Item(ItemId::new("quickclaw").expect("an item"));
            let works = move_priority::rolls_to_go_first(battle, holder, quick_claw, 1, 5)?;
            Ok(works.then_some(1))
        },
    }),
    ..Hooks::NONE
};
