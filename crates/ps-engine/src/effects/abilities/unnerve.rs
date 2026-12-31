//! Unnerve: shown when its holder comes in, ahead of other effects that act then
//! (Showdown's `onSwitchInPriority` of 1), and keeps its holder's foes from eating
//! berries.
//!
//! A foe's berry isn't eaten while it's on the field, silently: Showdown's
//! `onFoeTryEatItem`, run by the event runner as the foe is about to eat
//! (`held_items.rs`). Only once it has started, as Showdown's `unnerved`: a replacement
//! is on the field at a check for waiting effects before its ability starts, and a berry
//! can be eaten then. Starting sets the holder's ability state to
//! [`CurrentAbilityState::Unnerved`]; changing ability or leaving the field clears it.
//! It's shown only once until it ends, which can't matter without a way to start it
//! twice.

use crate::effects::{Hook, Hooks, TryEatItem};
use crate::{AbilityId, Arg, CurrentAbilityState, Effect, LineKind};

pub(super) const HOOKS: Hooks = Hooks {
    switch_in: Some(Hook {
        priority: 1,
        run: |battle, holder| {
            battle.write_ability_state(holder, CurrentAbilityState::Unnerved);
            let unnerve = AbilityId::new("unnerve").expect("an ability");
            let args = vec![
                battle.pokemon_arg(holder),
                Arg::Effect(Effect::Ability(unnerve)),
            ];
            battle.add(LineKind::Ability, args);
            Ok(())
        },
    }),
    foe_try_eat_item: Some(TryEatItem {
        priority: 0,
        run: |battle, holder, _, _| {
            let unnerved = holder.pokemon().is_some_and(|holder| {
                battle.state.pokemon(holder).ability_state == CurrentAbilityState::Unnerved
            });
            Ok(!unnerved)
        },
    }),
    ..Hooks::NONE
};
