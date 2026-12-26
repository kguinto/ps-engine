//! Cloud Nine: while its holder is on the field, the weather does nothing
//! (`effective_weather.rs`).
//!
//! As its holder comes in, it's announced, `-ability|p1a: Altaria|Cloud Nine`, then
//! Showdown runs `WeatherChange` on everyone on the field (`conditions/weather_change.rs`),
//! as Forecast reacts to. Given by a move or an ability (Showdown's `onStart`), it isn't
//! announced, but the weather change still runs. As it ends, when its holder switches
//! out, faints, loses it or has it suppressed, the weather change runs again (`onEnd`),
//! with the holder marked as no longer suppressing the weather (Showdown's
//! `abilityState.ending`), and the weather does what it does once more.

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
            battle.weather_changed()
        },
    }),
    start: Some(Hook {
        priority: 0,
        run: |battle, _| battle.weather_changed(),
    }),
    end: Some(|battle, holder, _| {
        battle.weather_suppression_ending = Some(holder);
        let changed = battle.weather_changed();
        battle.weather_suppression_ending = None;
        changed
    }),
    ..Hooks::NONE
};
