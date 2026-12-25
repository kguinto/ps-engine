//! Zoom Lens: raises the accuracy of its holder's moves by a fifth (×4915/4096) against a
//! target that has already moved this turn, or won't move.
//!
//! Its `onSourceModifyAccuracy`, at priority -2, is one of the multipliers of the
//! `ModifyAccuracy` event, chained before stat stages (`accuracy.rs`). It asks Showdown's
//! `willMove` of the target: whether a move of the target's is still in the turn's queue.

use crate::arithmetic::Modifier;
use crate::effects::{Hooks, ModifyAccuracy};

pub(super) const HOOKS: Hooks = Hooks {
    source_modify_accuracy: Some(ModifyAccuracy {
        priority: -2,
        run: |battle, _, _, target| Ok((!battle.will_move(target)).then_some(Modifier::of(4915))),
    }),
    ..Hooks::NONE
};
