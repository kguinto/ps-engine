//! Pressure: shown when its holder comes in, and a foe's move aimed at its holder uses
//! one more PP (Showdown's `onDeductPP`, its entry for the `DeductPP` event, `pp.rs`).

use crate::effects::{Hook, Hooks};
use crate::pp::DeductPp;
use crate::{AbilityId, Arg, Effect, LineKind};

pub(super) const HOOKS: Hooks = Hooks {
    switch_in: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            let pressure = AbilityId::new("pressure").expect("an ability");
            let args = vec![
                battle.pokemon_arg(holder),
                Arg::Effect(Effect::Ability(pressure)),
            ];
            battle.add(LineKind::Ability, args);
            Ok(())
        },
    }),
    deduct_pp: Some(DeductPp {
        priority: 0,
        run: |_, holder, user| (holder.side != user.side).then_some(1),
    }),
    ..Hooks::NONE
};
