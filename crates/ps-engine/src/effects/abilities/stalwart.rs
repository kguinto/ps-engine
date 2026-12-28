//! Stalwart: its holder's moves keep their target, and in Champions, from patch
//! 2026.12.2, get past a substitute.
//!
//! Its `onModifyMove`, at priority 1, run by the event runner just before the move's line
//! (`modify_move.rs`), marks the move as one that keeps its target, unless it's aimed its
//! own way (`scripted`), as Counter is: nothing draws it elsewhere, neither Follow Me nor
//! Lightning Rod (`move_drawing.rs`). Champions' version also gives every move of its
//! holder the `bypasssub` flag, so it hits through a substitute (`moves/substitute.rs`).
//! The Showdown each earlier patch is checked against has only the base game's, which
//! doesn't.
//!
//! Showdown's `getTarget` also asks for the ability by name, before the move is changed:
//! a move aimed at a Pokémon that has since swapped places, as by Ally Switch, follows
//! it (`swap_position.rs`), and a move aimed at random, as Outrage is, keeps the
//! Pokémon it was aimed at, with no pick, if it can still be aimed at (`targets.rs`).

use crate::effects::Hooks;
use crate::modify_move::ModifyMove;
use crate::{MoveTarget, PatchId};

pub(super) const HOOKS: Hooks = Hooks {
    modify_move: Some(ModifyMove {
        priority: 1,
        run: |battle, _, _, _, usable| {
            usable.tracks_target = usable.target != MoveTarget::Scripted;
            usable.bypasses_sub |= battle.state.patch() >= BYPASSES_SUB_FROM;
            Ok(true)
        },
    }),
    ..Hooks::NONE
};

/// The first patch with Champions' own Stalwart, which gets past a substitute.
const BYPASSES_SUB_FROM: PatchId = PatchId {
    year: 2026,
    month: 12,
    day: 2,
};
