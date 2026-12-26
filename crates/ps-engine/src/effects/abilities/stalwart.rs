//! Stalwart: its holder's moves keep their target, and in Champions get past a
//! substitute.
//!
//! Its `onModifyMove`, at priority 1, run by the event runner just before the move's line
//! (`modify_move.rs`), marks the move as one that keeps its target, unless it's aimed its
//! own way (`scripted`), as Counter is: nothing draws it elsewhere, neither Follow Me nor
//! Lightning Rod (`move_drawing.rs`). Champions' version also gives every move of its
//! holder the `bypasssub` flag, so it hits through a substitute (`moves/substitute.rs`).
//!
//! Showdown's `getTarget` also asks for the ability by name, before the move is changed:
//! a move aimed at a Pokémon that has since swapped places, as by Ally Switch, follows
//! it (`swap_position.rs`).

use crate::MoveTarget;
use crate::effects::Hooks;
use crate::modify_move::ModifyMove;

pub(super) const HOOKS: Hooks = Hooks {
    modify_move: Some(ModifyMove {
        priority: 1,
        run: |_, _, _, _, usable| {
            usable.tracks_target = usable.target != MoveTarget::Scripted;
            usable.bypasses_sub = true;
            Ok(true)
        },
    }),
    ..Hooks::NONE
};
