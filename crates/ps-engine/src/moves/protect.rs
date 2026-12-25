//! Protect: for the rest of the turn, moves that Protect blocks don't reach its user.
//!
//! It works only if someone still has to act this turn, and, used again straight after
//! another move of its family, only against the counter's odds (`conditions/stall.rs`).
//! When it works it starts a condition on its user for the turn, which says so, then
//! starts the counter or lengthens its odds.
//!
//! The condition stops a move with Protect's flag before its accuracy is checked, saying
//! `-activate|p2a: Snorlax|move: Protect`, as Showdown's `onTryHit` at priority 3, after
//! Psychic Terrain's, run by the event runner (`try_hit.rs`). Dragon Darts, while it's to
//! hit each of its targets once, is stopped without a word, and is to hit only the other
//! from now on (`smart_target.rs`).
//!
//! It also holds the state struct [`Protect`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use std::borrow::Cow;

use ps_data::MoveFlag;

use super::MoveHooks;
use crate::Visibility;
use crate::conditions::{ConditionHooks, Volatile};
use crate::effects::Hooks;
use crate::try_hit::TryHit;
use crate::{AbilityId, Arg, Effect, LineKind, MoveId, StepError};
use serde::{Deserialize, Serialize};

/// What the condition does beyond blocking moves: it lasts until the end of the turn,
/// and ends saying nothing.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: None,
    end: None,
    no_copy: false,
    visibility: Visibility::Log,
};

/// What the condition does at the moments the event runner runs: it stops a move with
/// Protect's flag aimed at its holder, at priority 3.
///
/// A move whose user's ability lets it through, as Champions' Unseen Fist does for a
/// contact move at reduced damage, isn't ported, and stops the battle.
pub(crate) const EVENTS: Hooks = Hooks {
    try_hit: Some(TryHit {
        priority: 3,
        run: |battle, _, at| {
            let flags = &at.usable.data.flags;
            if !flags.contains(&MoveFlag::Protect) {
                return Ok(true);
            }
            let unseen_fist = AbilityId::new("unseenfist").expect("an ability");
            if battle.state.pokemon(at.user).ability() == unseen_fist && at.usable.contact {
                return Err(StepError::Unported(Cow::Borrowed(
                    "ability: Unseen Fist through Protect, as Champions has it",
                )));
            }
            // Showdown's handler also ends Outrage's `lockedmove` early, which isn't
            // ported, so no Pokémon has it.
            if !std::mem::take(at.smart) {
                battle.add_activate(at.target, Arg::Effect(Effect::Move(id())));
            }
            Ok(false)
        },
    }),
    ..Hooks::NONE
};

fn id() -> MoveId {
    MoveId::new("protect").expect("Protect is a move")
}

/// Whether the effect that stopped a move at a target in the `TryHit` event is Protect's
/// condition, which isn't a failure: its handler gives Showdown's `NOT_FAIL`
/// (`move_result.rs`).
pub(crate) fn blocked(effect: Effect) -> bool {
    effect == Effect::Move(id())
}

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| {
        battle.start_volatile(user, Volatile::Protect(Protect {}), Some(1));
        let args = vec![battle.pokemon_arg(user), Arg::Effect(Effect::Move(id()))];
        battle.add(LineKind::SingleTurn, args);
        battle.add_stall(user);
        Ok(true)
    },
};

/// Protect's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Protect {}
