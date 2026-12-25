//! Wandering Spirit: an attacker that makes contact with its holder and hurts it swaps
//! abilities with it, as Skill Swap does (`ability_change.rs`).
//!
//! Showdown's `onDamagingHit`, with no order. The swap says `-activate|p2a:
//! Machamp|Skill Swap|Wandering Spirit|Guts|[of] p1a: Runerigus`, naming the attacker
//! first, and fails, saying nothing, if either has fainted or either ability can't be
//! swapped.

use crate::effects::{DamagingHit, Hooks};

pub(super) const HOOKS: Hooks = Hooks {
    damaging_hit: Some(DamagingHit {
        order: None,
        run: |battle, holder, hit, _| {
            // Protective Pads would stop it, but no item that does is ported.
            if hit.usable.contact {
                battle.skill_swap(hit.user, holder)?;
            }
            Ok(())
        },
    }),
    ..Hooks::NONE
};
