//! Belch: fails unless its user has eaten a berry in this battle (Showdown's `ateBerry`,
//! `item_history.rs`), which lasts even after it leaves the field.
//!
//! It's the move's `onTry`, so it fails loudly, `-fail|p1a: Swalot` and `[still]`, once
//! the log says it was used (`move_checks.rs`). In Champions it can always be chosen:
//! Champions takes away the `onDisableMove` that elsewhere keeps it from being chosen
//! until then.

use super::AttackHooks;
use crate::status_guards::Refusal;

pub(super) const HOOKS: AttackHooks = AttackHooks {
    try_use: Some(|battle, user| {
        let ate = battle.state.pokemon(user).item_history().ate_berry;
        (!ate).then_some(Refusal::Loud)
    }),
    ..AttackHooks::NONE
};
