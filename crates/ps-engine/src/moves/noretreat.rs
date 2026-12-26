//! No Retreat: its user raises its Attack, Defense, Special Attack, Special Defense and
//! Speed by 1 each, and can't switch out for as long as it stays on the field.
//!
//! It fails, `-fail`, if its user has used it since it came in (Showdown's `onTry`).
//! Otherwise it raises the stats, then starts its condition on its user, which traps it
//! with `trapped`, unlinked to anyone (`conditions/trapped.rs`), saying
//! `-activate|p1a: Falinks|trapped`, then `-start|p1a: Falinks|move: No Retreat`. If its
//! user is trapped that way already, as by Mean Look or Jaw Lock, Champions keeps the
//! condition but says nothing of it, so the move still can't be used again, where
//! Showdown's other formats drop it. The condition does nothing else, and Baton Pass
//! passes it on, though not the trap.
//!
//! It also holds the state struct [`NoRetreat`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use super::MoveHooks;
use crate::conditions::{ConditionHooks, Volatile, trapped};
use crate::status_guards::Refusal;
use crate::{Arg, Effect, MoveId, Visibility};
use serde::{Deserialize, Serialize};

/// Its id, the move's and the condition's.
const ID: &str = "noretreat";

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: Some(|battle, user| {
        let used = battle.state.pokemon(user).volatiles().contains(ID);
        used.then_some(Refusal::Loud)
    }),
    try_hit: None,
    hit: |battle, user, _| {
        if battle.state.pokemon(user).hp() == 0 {
            return Ok(false);
        }
        battle.start_volatile(user, Volatile::NoRetreat(NoRetreat {}), None);
        if trapped::start_unlinked(battle, user) {
            let no_retreat = MoveId::new(ID).expect("No Retreat is a move");
            battle.add_start(user, Arg::Effect(Effect::Move(no_retreat)));
        }
        Ok(true)
    },
};

/// What the condition does: nothing. It lasts while its holder is on the field.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: None,
    end: None,
    no_copy: false,
    visibility: Visibility::Log,
};

/// No Retreat's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoRetreat {}
