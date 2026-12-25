//! Skill Link: its holder's multi-hit moves hit as many times as they can, and those that
//! check their accuracy for each hit check it only once.
//!
//! Its `onModifyMove`, at priority 0, run by the event runner just before the move's line
//! (`modify_move.rs`), makes a move that hits 2 to 5 times hit 5 times, with no roll for
//! the number of hits (`attack.rs`), and takes away a move's `multiaccuracy`, as Triple
//! Axel's and Population Bomb's, so only the first hit's accuracy is checked
//! (`multiaccuracy.rs`).

use ps_data::MultiHit;

use crate::effects::Hooks;
use crate::modify_move::ModifyMove;

pub(super) const HOOKS: Hooks = Hooks {
    modify_move: Some(ModifyMove {
        priority: 0,
        run: |_, _, _, _, usable| {
            if let Some(MultiHit::Range(_, most)) = usable.multihit {
                usable.multihit = Some(MultiHit::Fixed(most));
            }
            usable.multiaccuracy = false;
            Ok(true)
        },
    }),
    ..Hooks::NONE
};
