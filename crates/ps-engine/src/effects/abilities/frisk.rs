//! Frisk: as its holder comes in, it names the item of each foe on the field that has
//! one, from the left: `-item|p2a: Snorlax|Leftovers|[from] ability: Frisk|[of] p1a:
//! Gardevoir`. It's Showdown's `onStart`, run with the other abilities that act then.

use crate::effects::{Hook, Hooks};
use crate::{AbilityId, Arg, Effect, LineKind};

pub(super) const HOOKS: Hooks = Hooks {
    switch_in: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            let frisk = Effect::Ability(AbilityId::new("frisk").expect("an ability"));
            for foe in battle.foes(holder) {
                let Some(item) = battle.state.pokemon(foe).item() else {
                    continue;
                };
                let args = vec![
                    battle.pokemon_arg(foe),
                    Arg::Effect(Effect::Item(item)),
                    Arg::from_effect(frisk),
                    Arg::of(battle.pokemon_arg(holder)),
                ];
                battle.add(LineKind::Item, args);
            }
            Ok(())
        },
    }),
    ..Hooks::NONE
};
