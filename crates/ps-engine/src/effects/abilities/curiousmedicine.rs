//! Curious Medicine: when its holder comes in, each ally next to it loses its stat
//! changes.
//!
//! Showdown's `onStart`: for each ally on the field with HP left, it sets every stat
//! back to 0 and says `-clearboost|p1b: Slowking|[from] ability: Curious
//! Medicine|[of] p1a: Slowking-Galar`, whether or not the ally had changes. Showdown's
//! `clearBoosts` runs no event, so nothing can stop it. Champions battles have at most
//! two Pokémon a side on the field, so every ally is next to it.

use crate::boosts::Boosts;
use crate::effects::{Hook, Hooks};
use crate::{AbilityId, Arg, Effect, LineKind};

pub(super) const HOOKS: Hooks = Hooks {
    switch_in: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            let ability = Effect::Ability(AbilityId::new("curiousmedicine").expect("an ability"));
            for ally in battle.with_hp_left(holder.side) {
                if ally == holder {
                    continue;
                }
                for stat in Boosts::STATS {
                    battle.set_boost(ally, stat, 0);
                }
                let of = battle.pokemon_arg(holder);
                let args = vec![
                    battle.pokemon_arg(ally),
                    Arg::from_effect(ability),
                    Arg::of(of),
                ];
                battle.add(LineKind::ClearBoost, args);
            }
            Ok(())
        },
    }),
    ..Hooks::NONE
};
