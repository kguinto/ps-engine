//! Rock Head: keeps recoil off its holder, with no line (`changes.rs`).
//!
//! Showdown's `onDamage` stops damage from recoil. Struggle's recoil doesn't reach it,
//! as Showdown takes it as direct damage (`moves/struggle.rs`).

use crate::effects::{Damage, Hooks};
use crate::{ConditionId, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    damage: Some(Damage {
        priority: 0,
        run: |_, _, amount, cause| {
            let recoil = Effect::Condition(ConditionId::new("recoil").expect("a condition"));
            Ok((cause != Some(recoil)).then_some(amount))
        },
    }),
    ..Hooks::NONE
};
