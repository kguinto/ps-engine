//! Pressure: shown when its holder comes in, and a foe's move aimed at its holder uses
//! one more PP (`use_move.rs`).

use crate::effects::{Hook, Hooks};
use crate::{AbilityId, Arg, Effect, LineKind};

pub(super) const HOOKS: Hooks = Hooks {
    switch_in: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            let pressure = AbilityId::new("pressure").expect("an ability");
            let args = vec![
                Arg::Pokemon(battle.pokemon_ref(holder)),
                Arg::Effect(Effect::Ability(pressure)),
            ];
            battle.add(LineKind::Ability, args);
            Ok(())
        },
    }),
    ..Hooks::NONE
};
