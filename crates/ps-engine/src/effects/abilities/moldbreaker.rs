//! Mold Breaker: shown when its holder comes in, and its holder's moves ignore other Pokémon's
//! breakable abilities while they're used (`broken_abilities.rs`).
//!
//! Showdown's `onModifyMove` sets `move.ignoreAbility`; the engine marks the move as it
//! starts being used (`use_move.rs`).

use crate::effects::{Hook, Hooks};
use crate::{AbilityId, Arg, Effect, LineKind};

pub(super) const HOOKS: Hooks = Hooks {
    switch_in: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            let ability = AbilityId::new("moldbreaker").expect("an ability");
            let args = vec![
                Arg::Pokemon(battle.pokemon_ref(holder)),
                Arg::Effect(Effect::Ability(ability)),
            ];
            battle.add(LineKind::Ability, args);
            Ok(())
        },
    }),
    ..Hooks::NONE
};
