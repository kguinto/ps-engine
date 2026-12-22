//! King's Rock: gives its holder's attacks a 1 in 10 chance to make their target flinch,
//! as a side effect after the move's own (`side_effects.rs`), unless the move can
//! already make it flinch.

use ps_data::{MoveCategory, SecondaryEffect};

use crate::effects::Hooks;

pub(super) const HOOKS: Hooks = Hooks {
    added_secondary: Some(|_, _, usable| {
        let data = usable.data;
        let flinches = data
            .secondaries
            .iter()
            .flatten()
            .chain(data.secondary.as_ref())
            .any(|effect| effect.volatile_status.as_deref() == Some("flinch"));
        (data.category != MoveCategory::Status && !flinches).then(|| SecondaryEffect {
            chance: Some(10),
            volatile_status: Some("flinch".into()),
            boosts: None,
            status: None,
            side_condition: None,
            slot_condition: None,
            pseudo_weather: None,
            terrain: None,
            weather: None,
            self_: None,
            handlers: None,
        })
    }),
    ..Hooks::NONE
};
