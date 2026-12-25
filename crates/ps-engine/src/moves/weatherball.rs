//! Weather Ball: a Normal move of 50 power, which in weather takes the weather's type and
//! doubles its power: Fire in sun, Water in rain, Rock in a sandstorm and Ice in snow.
//!
//! Its own `onModifyType` picks the type as it's used (`modify_type.rs`), before the
//! abilities that change a Normal move's type, as Aerilate does, which then leave it alone
//! in weather. Its `onModifyMove` doubles its power then too; here the power is worked
//! out with the damage instead, by the same weather, which nothing between the two can
//! change. Cloud Nine hides the weather from both, and a user with Mega Sol sees sun
//! whatever the weather (`effective_weather.rs`). Utility Umbrella would hide sun and rain
//! in Showdown, and it isn't in Champions.

use super::AttackHooks;
use crate::TypeName;
use crate::conditions::Weather;
use crate::effects::Hooks;
use crate::modify_type::ModifyType;

/// Its power: doubled in weather.
pub(super) const HOOKS: AttackHooks = AttackHooks {
    power: Some(|battle, hit| {
        let base = hit.usable.data.base_power;
        Ok(if battle.weather_for_move().is_some() {
            base * 2
        } else {
            base
        })
    }),
    ..AttackHooks::NONE
};

/// Its own handler in the `ModifyType` event: the weather's type, if there's weather.
pub(crate) const EVENTS: Hooks = Hooks {
    modify_type: Some(ModifyType {
        priority: 0,
        run: |battle, _, usable| {
            if let Some(weather) = battle.weather_for_move() {
                usable.kind = Some(match weather {
                    Weather::SunnyDay => TypeName::Fire,
                    Weather::RainDance => TypeName::Water,
                    Weather::Sandstorm => TypeName::Rock,
                    Weather::Snowscape => TypeName::Ice,
                });
            }
        },
    }),
    ..Hooks::NONE
};
