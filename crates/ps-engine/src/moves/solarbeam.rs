//! Solar Beam and Solar Blade: two-turn moves (`two_turn.rs`) that strike at once in sun
//! (`charge_turn.rs`), and are half as strong in rain, a sandstorm or snow.
//!
//! Their own `onBasePower` halves them, sorted with the user's other handlers in the
//! `BasePower` event (`damage/base_power.rs`), on whichever turn they strike. The weather
//! is the one the move's own effects see (`effective_weather.rs`): none under Cloud Nine,
//! and sun for a user with Mega Sol, which then keeps them at full power.

use crate::arithmetic::Modifier;
use crate::conditions::Weather;
use crate::effects::{BasePower, Hooks};

/// Their own handler in the `BasePower` event.
pub(crate) const EVENTS: Hooks = Hooks {
    base_power: Some(BasePower {
        priority: 0,
        run: |battle, _, _, _| {
            let weak = matches!(
                battle.weather_for_move(),
                Some(Weather::RainDance | Weather::Sandstorm | Weather::Snowscape)
            );
            Ok(weak.then_some(Modifier::HALF))
        },
    }),
    ..Hooks::NONE
};
