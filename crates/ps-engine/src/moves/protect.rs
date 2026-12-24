//! Protect: for the rest of the turn, moves that Protect blocks don't reach its user.
//!
//! It works only if someone still has to act this turn, and, used again straight after
//! another move of its family, only against the counter's odds (`conditions/stall.rs`).
//! When it works it starts a condition on its user for the turn, which says so, then
//! starts the counter or lengthens its odds.
//!
//! The condition stops a move with Protect's flag before its accuracy is checked
//! (`hit_steps.rs`), saying `-activate|p2a: Snorlax|move: Protect`, as Showdown's
//! `onTryHit` at priority 3, after Psychic Terrain's.

use super::MoveHooks;
use crate::Visibility;
use crate::conditions::{ConditionHooks, Protect, Volatile};
use crate::{Arg, Effect, LineKind, MoveId};

/// What the condition does beyond blocking moves: it lasts until the end of the turn,
/// and ends saying nothing.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: None,
    end: None,
    no_copy: false,
    visibility: Visibility::Log,
    drag_out: None,
};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| {
        battle.start_volatile(user, Volatile::Protect(Protect {}), Some(1));
        let args = vec![
            battle.pokemon_arg(user),
            Arg::Effect(Effect::Move(
                MoveId::new("protect").expect("Protect is a move"),
            )),
        ];
        battle.add(LineKind::SingleTurn, args);
        battle.add_stall(user);
        Ok(true)
    },
};
