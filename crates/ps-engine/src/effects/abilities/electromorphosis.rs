//! Electromorphosis: charges its holder up whenever an attack hurts it, doubling the
//! power of its next Electric move.
//!
//! It starts Charge's condition (`moves/charge.rs`), naming the attack and the ability:
//! `-start|p1a: Bellibolt|Charge|Dragon Claw|[from] ability: Electromorphosis`, and says
//! so again if the condition is already there. Not once its holder is out of HP. Its
//! order among the effects that react to a hit is 1, beside Rough Skin's.

use crate::effects::{DamagingHit, Hooks};
use crate::{AbilityId, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    damaging_hit: Some(DamagingHit {
        order: Some(1),
        run: |battle, holder, hit, _| {
            let ability = Effect::Ability(AbilityId::new("electromorphosis").expect("an ability"));
            crate::moves::charge::start_from_ability(
                battle,
                holder,
                ability,
                hit.user,
                hit.usable.id,
            )
        },
    }),
    ..Hooks::NONE
};
