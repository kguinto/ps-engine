//! Supersweet Syrup: the first time its holder comes in during a battle, it lowers the
//! evasion of each foe on the field by 1. It's Showdown's `onStart`, run with the other
//! abilities that act then.
//!
//! The ability is shown first, even with no foe: `-ability|p1a: Hydrapple|Supersweet
//! Syrup`. A foe behind a substitute is immune instead, and says so (`-immune`). The
//! holder keeps that it has acted for the rest of the battle, through switching out and
//! changes of ability (Showdown's `syrupTriggered`), so it never acts again, even if it
//! gets the ability back.

use crate::conditions::Substitute;
use crate::effects::{Hook, Hooks};
use crate::{AbilityId, Arg, BoostStat, Effect, LineKind};

pub(super) const HOOKS: Hooks = Hooks {
    switch_in: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            let used = battle.state.pokemon(holder).per_battle_ability_state();
            if used.supersweet_syrup_used {
                return Ok(());
            }
            battle.update_per_battle_ability_state(holder, |state| {
                state.supersweet_syrup_used = true;
            });
            let syrup = Effect::Ability(AbilityId::new("supersweetsyrup").expect("an ability"));
            let shown = vec![battle.pokemon_arg(holder), Arg::Effect(syrup)];
            battle.add(LineKind::Ability, shown);
            for foe in battle.foes(holder) {
                if battle
                    .state
                    .pokemon(foe)
                    .volatiles()
                    .get::<Substitute>()
                    .is_some()
                {
                    battle.add_immune(foe);
                } else {
                    battle.boost(foe, &[(BoostStat::Evasion, -1)], Some(holder), syrup, true)?;
                }
            }
            Ok(())
        },
    }),
    ..Hooks::NONE
};
