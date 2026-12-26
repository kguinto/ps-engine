//! Drizzle: sets rain when its holder comes in.

use crate::conditions::Weather;
use crate::effects::{Hook, Hooks};
use crate::{AbilityId, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    switch_in: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            let ability = AbilityId::new("drizzle").expect("drizzle is an ability");
            let weather = Weather::RainDance;
            battle.set_weather(weather, holder, Effect::Ability(ability))?;
            Ok(())
        },
    }),
    ..Hooks::NONE
};
