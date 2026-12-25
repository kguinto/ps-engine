//! Tangled Feet: halves the accuracy of moves aimed at its holder while it's confused.
//!
//! Its `onModifyAccuracy`, at priority -1, is one of the multipliers of the
//! `ModifyAccuracy` event, chained before stat stages (`accuracy.rs`). The ability is
//! breakable, so a move from a Pokémon with Mold Breaker ignores it
//! (`broken_abilities.rs`).

use crate::arithmetic::Modifier;
use crate::conditions::Confusion;
use crate::effects::{Hooks, ModifyAccuracy};
use crate::trace::Bearer;

pub(super) const HOOKS: Hooks = Hooks {
    modify_accuracy: Some(ModifyAccuracy {
        priority: -1,
        run: |battle, holder, _, _| {
            let Bearer::Pokemon(holder) = holder else {
                return Ok(None);
            };
            let confused = battle
                .state
                .pokemon(holder)
                .volatiles()
                .get::<Confusion>()
                .is_some();
            Ok(confused.then_some(Modifier::HALF))
        },
    }),
    ..Hooks::NONE
};
