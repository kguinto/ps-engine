//! Long Reach: its holder's moves don't make contact.
//!
//! Its `onModifyMove`, at priority 0, run by the event runner just before the move's line
//! (`modify_move.rs`), takes away the move's `contact` flag (`Usable::contact`), so
//! nothing that reacts to contact, such as Rough Skin, Rocky Helmet or Tough Claws, acts
//! on it.

use crate::effects::Hooks;
use crate::modify_move::ModifyMove;

pub(super) const HOOKS: Hooks = Hooks {
    modify_move: Some(ModifyMove {
        priority: 0,
        run: |_, _, _, _, usable| {
            usable.contact = false;
            Ok(true)
        },
    }),
    ..Hooks::NONE
};
