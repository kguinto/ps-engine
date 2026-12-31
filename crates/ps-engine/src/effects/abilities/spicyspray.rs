//! Spicy Spray: burns whoever hurts its holder with an attack, contact or not, with no
//! roll.
//!
//! It tries to burn the attacker, as Showdown's `trySetStatus`, even once its holder is
//! out of HP: `-status|p1a: Garchomp|brn|[from] ability: Spicy Spray|[of] p2a:
//! Scovillain`. An attacker that has left the field, as a Future Sight user can have,
//! isn't burned. The Showdown each patch before 2026.6.17 is checked against also says
//! `-immune` for an attacker that isn't burned because it's a Fire type with no status.

use crate::effects::{DamagingHit, Hooks};
use crate::set_status::Outcome;
use crate::{AbilityId, Effect, LineKind, PatchId, StatusId, TypeName};

pub(super) const HOOKS: Hooks = Hooks {
    damaging_hit: Some(DamagingHit {
        order: None,
        run: |battle, holder, hit, _| {
            let ability = Effect::Ability(AbilityId::new("spicyspray").expect("an ability"));
            let outcome = battle.try_set_status(hit.user, StatusId::Brn, holder, ability)?;
            let attacker = battle.state.pokemon(hit.user);
            if battle.state.patch() < QUIET_IMMUNITY_FROM
                && outcome != Outcome::Started
                && attacker.status().is_none()
                && attacker.types().contains(&TypeName::Fire)
            {
                let args = vec![battle.pokemon_arg(hit.user)];
                battle.add(LineKind::Immune, args);
            }
            Ok(())
        },
    }),
    ..Hooks::NONE
};

/// The first patch whose Showdown says nothing more when a Fire type isn't burned.
const QUIET_IMMUNITY_FROM: PatchId = PatchId {
    year: 2026,
    month: 6,
    day: 17,
};
