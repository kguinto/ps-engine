//! Snow Warning: sets snow when its holder comes in.

use crate::effects::{Hook, Hooks};
use crate::{AbilityId, ConditionId, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    switch_in: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            let ability = AbilityId::new("snowwarning").expect("snowwarning is an ability");
            let weather = ConditionId::new("snowscape").expect("snowscape is a condition");
            battle.set_weather(weather, holder, Effect::Ability(ability));
            Ok(())
        },
    }),
    ..Hooks::NONE
};
