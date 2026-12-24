//! Fairy Aura: raises the power of everyone's Fairy attacks by about a third, shown when
//! its holder comes in.
//!
//! It acts on any attack aimed at someone other than its user, Showdown's
//! `onAnyBasePower`, at priority 20. With two on the field, only the first to act
//! boosts a move. Aura Break would turn it around, but isn't in Champions.

use crate::arithmetic::Modifier;
use crate::effects::{BasePower, Hook, Hooks};
use crate::{AbilityId, Arg, Effect, LineKind, TypeName};

pub(super) const HOOKS: Hooks = Hooks {
    switch_in: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            // Not shown when it comes in under a move that ignores abilities.
            if battle.suppressing_ability(holder) {
                return Ok(());
            }
            let fairy_aura = AbilityId::new("fairyaura").expect("an ability");
            let args = vec![
                Arg::Pokemon(battle.pokemon_ref(holder)),
                Arg::Effect(Effect::Ability(fairy_aura)),
            ];
            battle.add(LineKind::Ability, args);
            Ok(())
        },
    }),
    any_base_power: Some(BasePower {
        priority: 20,
        run: |_, _, hit, _| {
            let boosted = hit.target != hit.user && hit.kind() == Some(TypeName::Fairy);
            Ok(boosted.then_some(Modifier::of(5448)))
        },
    }),
    ..Hooks::NONE
};
