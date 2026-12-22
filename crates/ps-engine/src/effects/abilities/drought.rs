//! Drought: sets harsh sunlight when its holder comes in.

use crate::effects::{Hook, Hooks};
use crate::{AbilityId, ConditionId, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    switch_in: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            let ability = AbilityId::new("drought").expect("drought is an ability");
            let weather = ConditionId::new("sunnyday").expect("sunnyday is a condition");
            battle.set_weather(weather, holder, Effect::Ability(ability));
            Ok(())
        },
    }),
    ..Hooks::NONE
};
