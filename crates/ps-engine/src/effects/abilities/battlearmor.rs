//! Battle Armor: its holder can't take a critical hit.
//!
//! Its `onCriticalHit` is `false`: asked once a hit on its holder would be critical
//! (`damage/crit.rs`), it makes the hit an ordinary one, saying nothing. The roll for the
//! critical hit is still made. The ability is breakable, so a move from a Pokémon with
//! Mold Breaker ignores it (`broken_abilities.rs`). Shell Armor is the same
//! (`shellarmor.rs`).

use crate::damage::CriticalHit;
use crate::effects::Hooks;

pub(super) const HOOKS: Hooks = Hooks {
    critical_hit: Some(NO_CRITICAL_HIT),
    ..Hooks::NONE
};

/// Showdown's `onCriticalHit: false`, which Shell Armor shares.
pub(super) const NO_CRITICAL_HIT: CriticalHit = CriticalHit {
    priority: 0,
    run: |_, _, _| false,
};
