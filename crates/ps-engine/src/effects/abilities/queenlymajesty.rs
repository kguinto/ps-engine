//! Queenly Majesty: while its holder is on the field, a foe can't use a move with raised
//! priority aimed at the holder or its ally, such as Quick Attack or a status move made
//! faster by Prankster.
//!
//! Showdown's `onFoeTryMove`, at priority 0 (`try_move.rs`), which it shares with
//! Armor Tail (`priority_guard.rs`).

use crate::effects::Hooks;
use crate::try_move::TryMove;

pub(super) const HOOKS: Hooks = Hooks {
    foe_try_move: Some(TryMove {
        priority: 0,
        run: |battle, holder, user, target, usable| {
            super::guard(battle, holder, user, target, usable, "queenlymajesty")
        },
    }),
    ..Hooks::NONE
};
