//! Rock Head: keeps recoil off its holder, with no line (`hp_loss.rs`).
//!
//! Showdown's `onDamage` stops damage from recoil. Struggle's recoil doesn't reach it,
//! as Showdown takes it as direct damage (`moves/struggle.rs`).

use crate::effects::{Damage, Hooks};
use crate::hp_loss::DamageCause;
use crate::{ConditionId, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    damage: Some(Damage {
        priority: 0,
        run: |_, _, amount, cause, _| {
            let recoil = Effect::Condition(ConditionId::new("recoil").expect("a condition"));
            Ok((cause != DamageCause::Effect(recoil)).then_some(amount))
        },
    }),
    ..Hooks::NONE
};
