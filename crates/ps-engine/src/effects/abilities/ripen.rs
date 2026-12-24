//! Ripen: doubles what its holder's berries do.
//!
//! As its holder is about to eat a berry it says so, with `-activate` (Showdown's
//! `onTryEatItem`, `changes.rs`'s `eat_item`). A berry's healing is doubled (`onTryHeal`,
//! `changes.rs`'s `heal`). A berry that halves a hit, such as Occa Berry, notes that it
//! was eaten (`onEatItem`), and Ripen halves the same hit again as one of the final
//! modifiers, after the berry's own (`onSourceModifyDamage` at priority -1), which
//! clears the note.
//!
//! It also says so as Leftovers heals its holder (`effects/items/leftovers.rs`).
//! Showdown has it do the same for Berry Juice, and double a berry's change to stats
//! (`onChangeBoost`); neither Berry Juice nor any berry that changes stats is ported.

use crate::arithmetic::Modifier;
use crate::effects::{Hooks, ModifyDamage};

pub(super) const HOOKS: Hooks = Hooks {
    source_modify_damage: Some(ModifyDamage {
        priority: -1,
        run: |battle, holder, _, _| {
            let Some(holder) = holder.pokemon() else {
                return Ok(None);
            };
            if !battle.state.pokemon(holder).ability_state.berry_weaken {
                return Ok(None);
            }
            battle.update_ability_state(holder, |state| state.berry_weaken = false);
            Ok(Some(Modifier::HALF))
        },
    }),
    ..Hooks::NONE
};
