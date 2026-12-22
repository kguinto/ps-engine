//! Parental Bond: its holder's attacks that hit one Pokémon once hit twice, the second
//! time at a quarter of the damage.
//!
//! Showdown's `onPrepareHit` makes the move hit twice, as if it were a multi-hit move,
//! unless it's a status move, already hits more than once, hits more than one Pokémon,
//! is a one-hit knockout move, charges first, strikes later, or its data says it can't
//! (`attack.rs`). The second hit's damage is cut where a spread move's would be
//! (Champions' `modifyDamage`, `damage.rs`). The hit count is said only if it hit twice.
//! Its own `onSourceModifySecondaries` is only for Secret Power, which isn't in
//! Champions.

use crate::effects::Hooks;

pub(super) const HOOKS: Hooks = Hooks::NONE;
