//! Parental Bond: its holder's attacks that hit one Pokémon once hit twice, the second
//! time at a quarter of the damage.
//!
//! Showdown's `onPrepareHit` makes the move hit twice, as if it were a multi-hit move,
//! unless it's a status move, already hits more than once, hits more than one Pokémon, is
//! a one-hit knockout move, charges first, strikes later, or is flagged `noparentalbond`:
//! each is a check of its own in Showdown's handler (`attack.rs`). Showdown also leaves
//! out Z-Moves and Max Moves, which Champions doesn't have. The second hit's damage is
//! cut where a spread move's would be (Champions' `modifyDamage`, `damage.rs`). The hit
//! count is said only if it hit twice. Its own `onSourceModifySecondaries` is only for
//! Secret Power, which isn't in Champions.

use crate::effects::Hooks;

pub(super) const HOOKS: Hooks = Hooks::NONE;
