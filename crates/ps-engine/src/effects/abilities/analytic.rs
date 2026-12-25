//! Analytic: raises the power of its holder's attacks by 30% when no one else on the
//! field still has a move to make this turn, at priority 21.

use crate::arithmetic::Modifier;
use crate::effects::{BasePower, Hooks};

pub(super) const HOOKS: Hooks = Hooks {
    base_power: Some(BasePower {
        priority: 21,
        run: |battle, _, hit, _| {
            let last = battle
                .state
                .active()
                .into_iter()
                .all(|(_, other)| other == hit.user || !battle.will_move(other));
            Ok(last.then_some(Modifier::of(5325)))
        },
    }),
    ..Hooks::NONE
};
