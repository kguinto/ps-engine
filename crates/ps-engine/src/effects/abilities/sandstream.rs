//! Sand Stream: sets a sandstorm when its holder comes in.

use crate::effects::{Hook, Hooks};
use crate::{AbilityId, ConditionId, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    switch_in: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            let ability = AbilityId::new("sandstream").expect("sandstream is an ability");
            let weather = ConditionId::new("sandstorm").expect("sandstorm is a condition");
            battle.set_weather(weather, holder, Effect::Ability(ability));
            Ok(())
        },
    }),
    ..Hooks::NONE
};
