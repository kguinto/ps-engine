//! Cloud Nine: while its holder is on the field, the weather does nothing
//! (`effective_weather.rs`).
//!
//! As its holder comes in, it's announced, `-ability|p1a: Altaria|Cloud Nine`, then
//! Showdown runs `WeatherChange` on everyone on the field. Given by a move or an ability
//! (Showdown's `onStart`), it isn't announced, but the weather change still runs. As it
//! ends, when its holder switches out, faints, loses it or has it suppressed, the weather
//! change runs again (`onEnd`), and the weather does what it does once more. Nothing
//! ported reacts to the weather change, but each is a moment for rolls.

use crate::effects::{Hook, Hooks};
use crate::{AbilityId, Arg, Effect, LineKind};

pub(super) const HOOKS: Hooks = Hooks {
    switch_in: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            let ability = AbilityId::new("cloudnine").expect("an ability");
            let args = vec![
                battle.pokemon_arg(holder),
                Arg::Effect(Effect::Ability(ability)),
            ];
            battle.add(LineKind::Ability, args);
            battle.weather_changed();
            Ok(())
        },
    }),
    start: Some(Hook {
        priority: 0,
        run: |battle, _| {
            battle.weather_changed();
            Ok(())
        },
    }),
    end: Some(|battle, _, _| battle.weather_changed()),
    ..Hooks::NONE
};
