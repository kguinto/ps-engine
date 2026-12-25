//! Poison Point: three times in ten, poisons an attacker that makes contact with its
//! holder.
//!
//! It works as Static and Flame Body do (`contact_status.rs`), with poison: it rolls
//! whenever a contact move hurts its holder, even if the attacker can't be poisoned,
//! then tries to poison it: `-status|p1a: Garchomp|psn|[from] ability: Poison
//! Point|[of] p2a: Nidoking`. The roll is named after the holder and the attacker:
//! `t3:p2a:poisonpoint:p1a:activates`.

use crate::effects::{DamagingHit, Hooks};
use crate::{AbilityId, Effect, StatusId};

pub(super) const HOOKS: Hooks = Hooks {
    damaging_hit: Some(DamagingHit {
        order: None,
        run: |battle, holder, hit, _| {
            let ability = Effect::Ability(AbilityId::new("poisonpoint").expect("an ability"));
            super::contact_status::give(battle, holder, hit.user, hit, ability, StatusId::Psn)
        },
    }),
    ..Hooks::NONE
};
