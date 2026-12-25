//! Infiltrator: its holder's moves get past the target's substitute, and the target
//! side's Reflect, Light Screen and Safeguard.
//!
//! Its `onModifyMove`, at priority 0, run by the event runner just before the move's line
//! (`modify_move.rs`), marks the move being used as one that `infiltrates`
//! ([`ActiveMove`](crate::broken_abilities::ActiveMove)), and each of those effects reads
//! the mark: Substitute (`moves/substitute.rs`), the screens (`damage/screens.rs`) and
//! Safeguard (`moves/safeguard.rs`), which lets through only a foe's move. Future Sight
//! landing from a holder still on the field gets past them too, as Showdown marks its
//! hit then (`moves/futuresight.rs`). It doesn't get past Protect.

use crate::effects::Hooks;
use crate::modify_move::ModifyMove;

pub(super) const HOOKS: Hooks = Hooks {
    modify_move: Some(ModifyMove {
        priority: 0,
        run: |battle, _, _, _, _| {
            if let Some(active) = battle.active_move.as_mut() {
                active.infiltrates = true;
            }
            Ok(true)
        },
    }),
    ..Hooks::NONE
};
