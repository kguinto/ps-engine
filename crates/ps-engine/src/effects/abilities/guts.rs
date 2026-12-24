//! Guts: raises its holder's Attack by half while it has a status condition.
//!
//! A burn doesn't halve the damage of its holder's physical moves either, which
//! `damage.rs` checks for, as Showdown's `modifyDamage` does.

use crate::arithmetic::Modifier;
use crate::effects::{Hooks, ModifyStat};

pub(super) const HOOKS: Hooks = Hooks {
    modify_atk: Some(ModifyStat {
        priority: 5,
        run: |battle, holder, _| {
            let status = battle.state.pokemon(holder).status();
            Ok(status.is_some().then_some(Modifier::ONE_AND_A_HALF))
        },
    }),
    ..Hooks::NONE
};
