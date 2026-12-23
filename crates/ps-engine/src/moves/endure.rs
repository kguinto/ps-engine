//! Endure: for the rest of the turn, a move can't knock its user out.
//!
//! It works as Protect does (`moves/protect.rs`): only if someone still has to act this
//! turn, and against the counter's odds if used straight after another move of its
//! family (`conditions/stall.rs`). When it works it starts a condition on its user for
//! the turn, which says so, then starts the counter or lengthens its odds.
//!
//! The condition leaves its holder 1 HP when a move would do as much damage as it has
//! left, or more, saying `-activate|p1a: Regidrago|move: Endure` first (`attack.rs`), as
//! Showdown's `onDamage`. Damage that isn't from a move, such as poison, isn't stopped.

use super::MoveHooks;
use crate::conditions::{ConditionHooks, Endure, Volatile};
use crate::{Arg, Effect, LineKind, MoveId};

/// What the condition does beyond leaving 1 HP: it lasts until the end of the turn, and
/// ends saying nothing.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: None,
    end: None,
};

/// The move, as the log names it.
pub(crate) fn effect() -> Effect {
    Effect::Move(MoveId::new("endure").expect("Endure is a move"))
}

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_hit: None,
    hit: |battle, user, _| {
        battle.start_volatile(user, Volatile::Endure(Endure {}), Some(1));
        let args = vec![
            Arg::Pokemon(battle.pokemon_ref(user)),
            Arg::Effect(effect()),
        ];
        battle.add(LineKind::SingleTurn, args);
        battle.add_stall(user);
        Ok(true)
    },
};
