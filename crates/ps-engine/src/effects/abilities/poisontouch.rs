//! Poison Touch: three times in ten, poisons a target its holder hurts with a contact
//! move.
//!
//! Showdown's `onSourceDamagingHit`, which the `DamagingHit` event asks of the attacker
//! once for each target hurt, after the target's own handlers that have no order
//! (`one_hit.rs`). It's Poison Point the other way round (`contact_status.rs`): it rolls
//! whenever a contact move hurts a target, even one that can't be poisoned, then tries
//! to poison it, `-status|p2a: Snorlax|psn|[from] ability: Poison Touch|[of] p1a:
//! Grimer`. The roll is named after the holder and the target:
//! `t3:p1a:poisontouch:p2a:activates`.
//!
//! A target with Shield Dust is never poisoned this way, and nothing is rolled, though
//! it isn't a side effect. Showdown asks `hasAbility`, which Mold Breaker doesn't get
//! past, so this compares the ability directly (Covert Cloak would stop it too, but
//! isn't in Champions).

use crate::effects::{DamagingHit, Hooks};
use crate::{AbilityId, Effect, StatusId};

pub(super) const HOOKS: Hooks = Hooks {
    source_damaging_hit: Some(DamagingHit {
        order: None,
        run: |battle, holder, hit, _| {
            if battle.state.pokemon(hit.target).ability().as_str() == "shielddust" {
                return Ok(());
            }
            let ability = Effect::Ability(AbilityId::new("poisontouch").expect("an ability"));
            super::contact_status::give(battle, holder, hit.target, hit, ability, StatusId::Psn)
        },
    }),
    ..Hooks::NONE
};
