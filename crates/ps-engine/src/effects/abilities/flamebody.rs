//! Flame Body: three times in ten, burns an attacker that makes contact with its holder.
//!
//! It rolls whenever a contact move hurts its holder, even if the attacker can't be
//! burned, then tries to burn the attacker, as Showdown's `trySetStatus`. The burn names
//! the ability and its holder: `-status|p1a: Garchomp|brn|[from] ability: Flame
//! Body|[of] p2a: Talonflame`. The roll is named like Cursed Body's:
//! `t3:p2a:flamebody:p1a:activates`. Static and Poison Point work the same way
//! (`contact_status.rs`).

use crate::effects::{DamagingHit, Hooks};
use crate::{AbilityId, Effect, StatusId};

pub(super) const HOOKS: Hooks = Hooks {
    damaging_hit: Some(DamagingHit {
        order: None,
        run: |battle, holder, hit, _| {
            let ability = Effect::Ability(AbilityId::new("flamebody").expect("an ability"));
            super::contact_status::give(battle, holder, hit.user, hit, ability, StatusId::Brn)
        },
    }),
    ..Hooks::NONE
};
