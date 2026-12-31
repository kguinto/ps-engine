//! Drought: sets harsh sunlight when its holder comes in.

use crate::conditions::Weather;
use crate::effects::{Hook, Hooks};
use crate::{AbilityId, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    switch_in: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            let ability = AbilityId::new("drought").expect("drought is an ability");
            let weather = Weather::SunnyDay;
            battle.set_weather(weather, holder, Effect::Ability(ability))?;
            Ok(())
        },
    }),
    ..Hooks::NONE
};
