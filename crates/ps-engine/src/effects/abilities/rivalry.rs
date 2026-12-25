//! Rivalry: raises the power of its holder's attacks by a quarter on a target of its
//! own gender, and lowers it by a quarter on one of the other, at priority 24. Nothing
//! changes if either is genderless.

use crate::Gender;
use crate::arithmetic::Modifier;
use crate::effects::{BasePower, Hooks};

pub(super) const HOOKS: Hooks = Hooks {
    base_power: Some(BasePower {
        priority: 24,
        run: |battle, _, hit, _| {
            let user = battle.state.pokemon(hit.user).gender();
            let target = battle.state.pokemon(hit.target).gender();
            // Showdown gives a genderless Pokémon no gender at all.
            Ok(match (user, target) {
                (Gender::N, _) | (_, Gender::N) => None,
                _ if user == target => Some(Modifier::of(5120)),
                _ => Some(Modifier::THREE_QUARTERS),
            })
        },
    }),
    ..Hooks::NONE
};
