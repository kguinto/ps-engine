//! Hydration: at the end of each turn of rain, its holder is cured of its status.
//!
//! Showdown's `onResidual`, order 5 and sub-order 3 (`end_of_turn.rs`), as Shed Skin's,
//! but with no roll: if its holder has a status and the rain is in effect
//! (`effective_weather.rs`), it says `-activate|p1a: Vaporeon|ability: Hydration`, then
//! cures the status.

use crate::conditions::Weather;
use crate::effects::{Hooks, Residual};
use crate::{AbilityId, Arg, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    residual: Some(Residual {
        order: 5,
        sub_order: 3,
        run: |battle, holder| {
            let pokemon = battle.state.pokemon(holder);
            if pokemon.status().is_none() || !battle.weather_in_effect(Weather::RainDance) {
                return Ok(());
            }
            let ability = Effect::Ability(AbilityId::new("hydration").expect("an ability"));
            battle.add_activate(holder, Arg::Effect(ability));
            battle.cure_status(holder);
            Ok(())
        },
    }),
    ..Hooks::NONE
};
