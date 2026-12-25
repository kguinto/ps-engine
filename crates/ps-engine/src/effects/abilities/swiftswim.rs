//! Swift Swim: doubles its holder's Speed in rain, as Showdown's `onModifySpe`
//! (`speed.rs`).

use crate::arithmetic::Modifier;
use crate::conditions::Weather;
use crate::effects::Hooks;
use crate::speed::ModifySpe;

pub(super) const HOOKS: Hooks = Hooks {
    modify_spe: Some(ModifySpe {
        priority: 0,
        run: |battle, _, speed| {
            if battle.state.field().weather_is(Weather::RainDance) {
                speed.chain(Modifier::DOUBLE);
            }
        },
    }),
    ..Hooks::NONE
};
