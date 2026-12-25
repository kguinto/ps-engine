//! Static: three times in ten, paralyzes an attacker that makes contact with its holder.
//!
//! It works as Flame Body does (`contact_status.rs`), with paralysis for the burn: it rolls
//! whenever a contact move hurts its holder, even if the attacker can't be paralyzed,
//! then tries to paralyze the attacker, as Showdown's `trySetStatus`:
//! `-status|p1a: Garchomp|par|[from] ability: Static|[of] p2a: Pikachu`. The roll is
//! named like Flame Body's: `t3:p2a:static:p1a:activates`.

use crate::effects::{DamagingHit, Hooks};
use crate::{AbilityId, Effect, StatusId};

pub(super) const HOOKS: Hooks = Hooks {
    damaging_hit: Some(DamagingHit {
        order: None,
        run: |battle, holder, hit, _| {
            let ability = Effect::Ability(AbilityId::new("static").expect("an ability"));
            super::contact_status::give(battle, holder, hit.user, hit, ability, StatusId::Par)
        },
    }),
    ..Hooks::NONE
};
