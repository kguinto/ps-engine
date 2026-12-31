//! Sand Spit: starts a sandstorm whenever an attack hurts its holder, even one that
//! knocks it out.
//!
//! It sets the weather as Sand Stream does (`sandstream.rs`), naming the ability and
//! its holder, and does nothing if a sandstorm is already raging.

use crate::conditions::Weather;
use crate::effects::{DamagingHit, Hooks};
use crate::{AbilityId, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    damaging_hit: Some(DamagingHit {
        order: None,
        run: |battle, holder, _, _| {
            let ability = Effect::Ability(AbilityId::new("sandspit").expect("an ability"));
            battle.set_weather(Weather::Sandstorm, holder, ability)?;
            Ok(())
        },
    }),
    ..Hooks::NONE
};
