//! Drizzle: sets rain when its holder comes in.

use crate::effects::{Hook, Hooks};
use crate::{AbilityId, ConditionId, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    switch_in: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            let ability = AbilityId::new("drizzle").expect("drizzle is an ability");
            let weather = ConditionId::new("raindance").expect("raindance is a condition");
            battle.set_weather(weather, holder, Effect::Ability(ability));
            Ok(())
        },
    }),
    ..Hooks::NONE
};
