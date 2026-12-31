//! Costar: as its holder comes in, it takes on its ally's stat stages and the conditions
//! that raise the ally's critical-hit stage, then says so: `-copyboost|p1a: Flamigo|p1b:
//! Salamence|[from] ability: Costar`. With no ally on the field, nothing happens. It's
//! Showdown's `onStart`, run at priority -2, after the abilities that act at 0.
//!
//! Every stage is set to the ally's, those at 0 too. Then the conditions that raise the
//! ally's critical-hit stage are copied in place of the holder's own (`crit_raises.rs`).

use crate::effects::{Hook, Hooks};
use crate::{AbilityId, Arg, Boosts, Effect, LineKind};

pub(super) const HOOKS: Hooks = Hooks {
    switch_in: Some(Hook {
        priority: -2,
        run: |battle, holder| {
            let Some(ally) = battle
                .with_hp_left(holder.side)
                .into_iter()
                .find(|id| *id != holder)
            else {
                return Ok(());
            };
            let boosts = *battle.state.pokemon(ally).boosts();
            for stat in Boosts::STATS {
                battle.set_boost(holder, stat, boosts.get(stat));
            }
            let costar = Effect::Ability(AbilityId::new("costar").expect("an ability"));
            battle.copy_crit_raises(holder, ally, holder, costar)?;
            let args = vec![
                battle.pokemon_arg(holder),
                battle.pokemon_arg(ally),
                Arg::from_effect(costar),
            ];
            battle.add(LineKind::CopyBoost, args);
            Ok(())
        },
    }),
    ..Hooks::NONE
};
