//! Suction Cups: its holder can't be forced out by a move such as Roar or Dragon Tail.
//!
//! It says so, with `-activate`, and the move doesn't fail (`drag.rs`).

use crate::drag::DragOut;
use crate::effects::Hooks;
use crate::{AbilityId, Arg, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    drag_out: Some(DragOut {
        priority: 1,
        refuses: false,
        run: |battle, holder| {
            let suction_cups = AbilityId::new("suctioncups").expect("an ability");
            battle.add_activate(holder, Arg::Effect(Effect::Ability(suction_cups)));
            false
        },
    }),
    ..Hooks::NONE
};
