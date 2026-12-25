//! Quick Feet: raises its holder's Speed by half while it has a status, as Showdown's
//! `onModifySpe` (`speed.rs`). Paralysis also checks for it, and doesn't halve its
//! holder's Speed (`paralysis.rs`).

use crate::arithmetic::Modifier;
use crate::effects::Hooks;
use crate::speed::ModifySpe;

pub(super) const HOOKS: Hooks = Hooks {
    modify_spe: Some(ModifySpe {
        priority: 0,
        run: |battle, holder, speed| {
            if battle.state.pokemon(holder).status().is_some() {
                speed.chain(Modifier::ONE_AND_A_HALF);
            }
        },
    }),
    ..Hooks::NONE
};
