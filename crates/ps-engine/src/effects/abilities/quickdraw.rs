//! Quick Draw: sometimes lets its holder attack before others with the same priority.
//!
//! Its `onFractionalPriority`, with priority -1 (after Stall's, before Quick Claw's),
//! rolls 3 in 10 as choices are made for a move that isn't a status move, a recharge
//! included: Showdown asks for it with its Recharge move, which has no data and so no
//! category (`move_priority.rs`). When it
//! works it says so before the turn's first line, and the move gets a tenth of priority,
//! so Quick Claw doesn't roll for it too. It rolls again for an attack Instruct adds, the
//! second roll in the turn named `#2`.

use ps_data::MoveCategory;

use crate::effects::Hooks;
use crate::move_priority::{self, FractionalPriority};
use crate::use_move::Chosen;
use crate::{AbilityId, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    fractional_priority: Some(FractionalPriority {
        priority: -1,
        run: |battle, holder, chosen, _| {
            if let Chosen::Move(id) = chosen
                && battle.patch.moves[id.as_str()].category == MoveCategory::Status
            {
                return Ok(None);
            }
            let quick_draw = Effect::Ability(AbilityId::new("quickdraw").expect("an ability"));
            let works = move_priority::rolls_to_go_first(battle, holder, quick_draw, 3, 10)?;
            Ok(works.then_some(1))
        },
    }),
    ..Hooks::NONE
};
