//! Sand Rush: doubles its holder's Speed in a sandstorm, as Showdown's `onModifySpe`
//! (`speed.rs`), and keeps the sandstorm from hurting it, as Sand Veil's `onImmunity`
//! does (`status_immunity.rs`).

use crate::arithmetic::Modifier;
use crate::conditions::Weather;
use crate::effects::Hooks;
use crate::speed::ModifySpe;

pub(super) const HOOKS: Hooks = Hooks {
    modify_spe: Some(ModifySpe {
        priority: 0,
        run: |battle, _, speed| {
            if battle.weather_in_effect(Weather::Sandstorm) {
                speed.chain(Modifier::DOUBLE);
            }
        },
    }),
    immunity: Some(super::sandveil::SANDSTORM_IMMUNITY),
    ..Hooks::NONE
};
