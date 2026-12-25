//! Sand Force: raises the power of its holder's Rock, Ground and Steel moves by 30% in a
//! sandstorm, and keeps the sandstorm from hurting it: its `onImmunity`, which the event
//! runner runs (`status_immunity.rs`).

use crate::TypeName;
use crate::arithmetic::Modifier;
use crate::conditions::Weather;
use crate::effects::{BasePower, Hooks};

pub(super) const HOOKS: Hooks = Hooks {
    base_power: Some(BasePower {
        priority: 21,
        run: |battle, _, hit, _| {
            let sand = battle.state.field().weather_is(Weather::Sandstorm);
            let kind = matches!(
                hit.kind(),
                Some(TypeName::Rock | TypeName::Ground | TypeName::Steel)
            );
            Ok((sand && kind).then_some(Modifier::of(5325)))
        },
    }),
    immunity: Some(super::sandveil::SANDSTORM_IMMUNITY),
    ..Hooks::NONE
};
