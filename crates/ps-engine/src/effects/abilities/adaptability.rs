//! Adaptability: doubles the same-type bonus of its holder's attacks, in place of half
//! again, as Showdown's `onModifySTAB` (`damage/stab.rs`). Moves of other types get no
//! bonus still.

use crate::arithmetic::Modifier;
use crate::damage::ModifyStab;
use crate::effects::Hooks;

pub(super) const HOOKS: Hooks = Hooks {
    modify_stab: Some(ModifyStab {
        priority: 0,
        run: |battle, holder, hit, _| {
            let types = battle.state.pokemon(holder).types();
            // Showdown gives 2.25 for a bonus of 2, which only Terastallizing gives, and
            // Champions doesn't have.
            hit.kind()
                .filter(|kind| types.contains(kind))
                .map(|_| Modifier::DOUBLE)
        },
    }),
    ..Hooks::NONE
};
