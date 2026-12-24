//! Unnerve: shown when its holder comes in, ahead of other effects that act then
//! (Showdown's `onSwitchInPriority` of 1), and keeps its holder's foes from eating
//! berries.
//!
//! A foe's berry isn't eaten while it's on the field, silently: `Battle::eat_item`
//! checks for it, as Showdown's `onFoeTryEatItem` (`changes.rs`). Only once it has
//! started, as Showdown's `unnerved`: a replacement is on the field at a check for
//! waiting effects before its ability starts, and a berry can be eaten then. Starting
//! sets the holder's `ability_state.seeking`; changing ability or leaving the field clears it. It's
//! shown only once until it ends, which can't matter without a way to start it twice.

use crate::effects::{Hook, Hooks};
use crate::{AbilityId, Arg, Effect, LineKind};

pub(super) const HOOKS: Hooks = Hooks {
    switch_in: Some(Hook {
        priority: 1,
        run: |battle, holder| {
            battle.update_ability_state(holder, |state| state.seeking = true);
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
