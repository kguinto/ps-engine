//! Chlorophyll: doubles its holder's Speed in the sun, as Showdown's `onModifySpe`
//! (`speed.rs`).

use crate::arithmetic::Modifier;
use crate::conditions::Weather;
use crate::effects::Hooks;
use crate::speed::ModifySpe;

pub(super) const HOOKS: Hooks = Hooks {
    modify_spe: Some(ModifySpe {
        priority: 0,
        run: |battle, _, speed| {
            if battle.state.field().weather_is(Weather::SunnyDay) {
                speed.chain(Modifier::DOUBLE);
            }
        },
    }),
    ..Hooks::NONE
};
