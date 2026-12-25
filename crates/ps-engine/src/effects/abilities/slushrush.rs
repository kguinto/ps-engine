//! Slush Rush: doubles its holder's Speed in snow, as Showdown's `onModifySpe`
//! (`speed.rs`). Showdown also counts hail, which Champions doesn't have.

use crate::arithmetic::Modifier;
use crate::conditions::Weather;
use crate::effects::Hooks;
use crate::speed::ModifySpe;

pub(super) const HOOKS: Hooks = Hooks {
    modify_spe: Some(ModifySpe {
        priority: 0,
        run: |battle, _, speed| {
            if battle.weather_in_effect(Weather::Snowscape) {
                speed.chain(Modifier::DOUBLE);
            }
        },
    }),
    ..Hooks::NONE
};
