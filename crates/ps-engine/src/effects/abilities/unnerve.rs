//! Unnerve: shown when its holder comes in, ahead of other effects that act then
//! (Showdown's `onSwitchInPriority` of 1), and keeps its holder's foes from eating
//! berries.
//!
//! No berry the engine has ported is eaten: a Sitrus Berry stops the battle where it
//! would be (`attack.rs`, `field_countdown.rs`), Unnerve or not. Porting a berry has to
//! check for Unnerve, as Showdown's `onFoeTryEatItem`. Showdown shows it only once until
//! it ends, which can't matter without a way to start it twice.

use crate::effects::{Hook, Hooks};
use crate::{AbilityId, Arg, Effect, LineKind};

pub(super) const HOOKS: Hooks = Hooks {
    switch_in: Some(Hook {
        priority: 1,
        run: |battle, holder| {
            let unnerve = AbilityId::new("unnerve").expect("an ability");
            let args = vec![
                Arg::Pokemon(battle.pokemon_ref(holder)),
                Arg::Effect(Effect::Ability(unnerve)),
            ];
            battle.add(LineKind::Ability, args);
            Ok(())
        },
    }),
    ..Hooks::NONE
};
