//! Gale Wings: raises the priority of its holder's Flying-type moves by 1 while it has
//! full HP, each time the moves are put in order (`move_priority.rs`), with Showdown's
//! `onModifyPriority`.
//!
//! Showdown sorts the moves still to come again before each one, so a holder hurt
//! earlier in the turn, before it moves, loses the extra priority for that move. The type
//! is the move's own: nothing changes a move's type before it's used.

use ps_data::TypeName;

use crate::effects::Hooks;
use crate::move_priority::ModifyPriority;

pub(super) const HOOKS: Hooks = Hooks {
    modify_priority: Some(ModifyPriority {
        priority: 0,
        run: |battle, holder, data, priority| {
            let pokemon = battle.state.pokemon(holder);
            (data.r#type == TypeName::Flying && pokemon.hp() == pokemon.stats().hp)
                .then_some(priority + 1)
        },
    }),
    ..Hooks::NONE
};
