//! Flinching: a Pokémon hit by a move that makes it flinch can't move this turn.
//!
//! A move's side effect starts it (`side_effects.rs`), and it stops its holder's move:
//! `cant|p1a: Snorlax|flinch`, Showdown's `onBeforeMove` at priority 8, after sleep's
//! (`move_checks.rs`). It lasts until the end of the turn, when it goes, saying nothing.
//!
//! Once it has said so, the holder's effects react to the flinch: Showdown's `Flinch`
//! event, run by the event runner, as Steadfast raises its holder's Speed. Showdown would
//! ask its allies', foes' and everyone's too, but no effect in Champions has one, and
//! only one of the holder's own ported effects does, so there's no tie to roll
//! ([`Battle::run_untied_event`](crate::battle::Battle::run_untied_event)).
//!
//! It also holds the state struct [`Flinch`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use std::ops::ControlFlow;

use super::ConditionHooks;
use crate::effects::Hooks;
use crate::event_runner;
use crate::move_checks::BeforeMove;
use crate::{Arg, Handler, Visibility};
use serde::{Deserialize, Serialize};

/// What the condition does beyond stopping a move.
pub(crate) const HOOKS: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: None,
    end: None,
    no_copy: false,
    visibility: Visibility::Log,
};

/// What the condition does at the moments the event runner runs: it stops its holder's
/// move (`onBeforeMove`, priority 8).
pub(crate) const EVENTS: Hooks = Hooks {
    before_move: Some(BeforeMove {
        priority: 8,
        run: |battle, _, user, _| {
            battle.add_cant(user, Arg::Text("flinch".into()));
            let found = event_runner::on_pokemon(battle, user, Handler::Flinch, |hooks| {
                hooks.flinch.map(|hook| (hook.priority, hook.run))
            });
            battle.run_untied_event(found, |battle, handler| {
                (handler.hook)(battle, user)?;
                Ok(ControlFlow::Continue(()))
            })?;
            Ok(false)
        },
    }),
    ..Hooks::NONE
};

/// Flinching's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Flinch {}
