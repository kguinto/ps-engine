//! Assault Vest: raises its holder's Special Defense by half as it's hit (`damage.rs`),
//! and disables its status moves (`next_turn.rs`). Showdown leaves Me First usable, but
//! no Pokémon in Champions learns it.

use ps_data::MoveCategory;

use crate::arithmetic::Modifier;
use crate::effects::{Hooks, ModifyStat};

pub(super) const HOOKS: Hooks = Hooks {
    modify_special_defense: Some(ModifyStat {
        priority: 1,
        run: |_, _, _| Ok(Some(Modifier::ONE_AND_A_HALF)),
    }),
    disable_move: Some(|battle, _, id| {
        battle.patch.moves[id.as_str()].category == MoveCategory::Status
    }),
    ..Hooks::NONE
};
