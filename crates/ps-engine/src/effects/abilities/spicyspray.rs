//! Spicy Spray: burns whoever hurts its holder with an attack, contact or not, with no
//! roll.
//!
//! It tries to burn the attacker, as Showdown's `trySetStatus`, even once its holder is
//! out of HP: `-status|p1a: Garchomp|brn|[from] ability: Spicy Spray|[of] p2a:
//! Scovillain`. An attacker that has left the field, as a Future Sight user can have,
//! isn't burned.

use crate::effects::{DamagingHit, Hooks};
use crate::{AbilityId, Effect, StatusId};

pub(super) const HOOKS: Hooks = Hooks {
    damaging_hit: Some(DamagingHit {
        order: None,
        run: |battle, holder, hit, _| {
            let ability = Effect::Ability(AbilityId::new("spicyspray").expect("an ability"));
            battle.try_set_status(hit.user, StatusId::Brn, holder, ability)?;
            Ok(())
        },
    }),
    ..Hooks::NONE
};
