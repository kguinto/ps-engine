//! Hospitality: as its holder comes in, it heals its ally on the field by a quarter of
//! the ally's maximum HP, rounded down: `-heal|p1b: Machamp|120/167|[from] ability:
//! Hospitality|[of] p1a: Sinistcha`. Nothing happens with no ally, or one at full HP.
//! It's Showdown's `onStart`, run at priority -2, after the abilities that act at 0.
//! Champions battles have at most two Pokémon a side on the field, so the ally is next to
//! it.

use crate::effects::{Hook, Hooks};
use crate::{AbilityId, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    switch_in: Some(Hook {
        priority: -2,
        run: |battle, holder| {
            let hospitality = Effect::Ability(AbilityId::new("hospitality").expect("an ability"));
            for ally in battle.with_hp_left(holder.side) {
                if ally == holder {
                    continue;
                }
                let quarter = (u32::from(battle.state.pokemon(ally).stats().hp) / 4).max(1);
                battle.heal(ally, quarter, (hospitality, holder))?;
            }
            Ok(())
        },
    }),
    ..Hooks::NONE
};
