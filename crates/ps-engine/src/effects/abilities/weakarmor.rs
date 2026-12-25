//! Weak Armor: lowers its holder's Defense by one stage and raises its Speed by two
//! whenever a physical attack hurts it.
//!
//! The holder causes the change itself, so effects that stop drops caused by others
//! don't stop the Defense drop. The line shows the ability once:
//! `-ability|p2a: Skarmory|Weak Armor|boost`, then each change.

use ps_data::MoveCategory;

use crate::effects::{DamagingHit, Hooks};
use crate::{AbilityId, BoostStat, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    damaging_hit: Some(DamagingHit {
        order: None,
        run: |battle, holder, hit, _| {
            if hit.usable.data.category != MoveCategory::Physical {
                return Ok(());
            }
            let ability = Effect::Ability(AbilityId::new("weakarmor").expect("an ability"));
            let changes = [(BoostStat::Def, -1), (BoostStat::Spe, 2)];
            battle.boost(holder, &changes, Some(holder), ability, false)?;
            Ok(())
        },
    }),
    ..Hooks::NONE
};
