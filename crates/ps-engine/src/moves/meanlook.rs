//! Mean Look, and Block, whose code is the same: its target can't switch out while its
//! user is on the field.
//!
//! A Ghost-type target is immune, `-immune|p2a: Banette`, as its `onTryImmunity` asks
//! (`hit_immunity.rs`). Otherwise it traps its target with a condition linked to its user
//! (`conditions/trapped.rs`), saying `-activate|p1a: Snorlax|trapped`, and fails if the
//! target is trapped that way already or either has fainted. Protect doesn't stop it, as
//! it lacks the `protect` flag.

use super::MoveHooks;
use crate::battle::Battle;
use crate::conditions::trapped;
use crate::{PokemonId, TypeName};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, target| Ok(trapped::start(battle, target, user)),
};

/// Whether it can affect a target: Showdown's `runTrappingImmunity`, as a Ghost type
/// can't be trapped.
pub(super) fn try_immunity(battle: &Battle<'_>, target: PokemonId) -> bool {
    !battle
        .state
        .pokemon(target)
        .types()
        .contains(&TypeName::Ghost)
}
