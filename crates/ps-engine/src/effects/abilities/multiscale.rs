//! Multiscale: halves the damage its holder takes from an attack while it's at full HP,
//! as a final modifier (Showdown's `onSourceModifyDamage`, `damage/final_modifiers.rs`).
//! Mold Breaker ignores it.

use crate::arithmetic::Modifier;
use crate::effects::{Hooks, ModifyDamage};

pub(super) const HOOKS: Hooks = Hooks {
    source_modify_damage: Some(ModifyDamage {
        priority: 0,
        run: |battle, holder, _, _| {
            let holder = holder.pokemon().expect("an ability is held by a Pokémon");
            let pokemon = battle.state.pokemon(holder);
            Ok((pokemon.hp() >= pokemon.stats().hp).then_some(Modifier::HALF))
        },
    }),
    ..Hooks::NONE
};
