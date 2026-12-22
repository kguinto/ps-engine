//! Rock Head: keeps recoil off its holder, with no line (`changes.rs`).
//!
//! Showdown's `onDamage` stops damage from recoil unless the move is Struggle, which
//! isn't ported.

use crate::effects::{DamageHook, Hooks};
use crate::{ConditionId, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    damage: Some(DamageHook {
        priority: 0,
        run: |_, _, amount, cause| {
            let recoil = Effect::Condition(ConditionId::new("recoil").expect("a condition"));
            (cause != Some(recoil)).then_some(amount)
        },
    }),
    ..Hooks::NONE
};
