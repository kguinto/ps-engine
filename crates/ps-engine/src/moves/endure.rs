//! Endure: for the rest of the turn, a move can't knock its user out.
//!
//! It works as Protect does (`moves/protect.rs`): only if someone still has to act this
//! turn, and against the counter's odds if used straight after another move of its
//! family (`conditions/stall.rs`). When it works it starts a condition on its user for
//! the turn, which says so, then starts the counter or lengthens its odds.
//!
//! The condition leaves its holder 1 HP when a move would do as much damage as it has
//! left, or more, saying `-activate|p1a: Regidrago|move: Endure` first, as Showdown's
//! `onDamage` at priority -10, before Sturdy's (-30) and Focus Sash's (-40), in the
//! `Damage` event (`changes.rs`). Damage that isn't from a move, such as poison, isn't
//! stopped.

use super::MoveHooks;
use crate::conditions::{ConditionHooks, Endure, Volatile};
use crate::effects::{Damage, Hooks};
use crate::{Arg, Effect, LineKind, MoveId};

/// What the condition does beyond leaving 1 HP: it lasts until the end of the turn, and
/// ends saying nothing.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: None,
    end: None,
    no_copy: false,
    drag_out: None,
};

/// The move, as the log names it.
pub(crate) fn effect() -> Effect {
    Effect::Move(MoveId::new("endure").expect("Endure is a move"))
}

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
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

/// The condition's `onDamage`: a move's hit that would take all its holder's HP leaves
/// it 1.
pub(crate) const EVENTS: Hooks = Hooks {
    damage: Some(DAMAGE),
    ..Hooks::NONE
};

const DAMAGE: Damage = Damage {
    priority: -10,
    run: |battle, holder, amount, cause| {
        let hp = u32::from(battle.state.pokemon(holder).hp());
        // Only a move's hit: `cause` is `None` for one.
        if cause.is_some() || amount < hp {
            return Ok(Some(amount));
        }
        let args = vec![
            Arg::Pokemon(battle.pokemon_ref(holder)),
            Arg::Effect(effect()),
        ];
        battle.add(LineKind::Activate, args);
        Ok(Some(hp - 1))
    },
};
