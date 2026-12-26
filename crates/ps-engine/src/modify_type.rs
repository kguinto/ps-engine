//! The `ModifyType` event: what changes a move's type as its user uses it, just before
//! its `move` line, as Showdown's `useMoveInner` asks.
//!
//! Showdown asks it in two parts, each just before the `ModifyMove` part of the same kind
//! (`modify_move.rs` runs them in that order). First the move's own `onModifyType`, with
//! `singleEvent`, so it runs alone ([`Battle::run_single_event`]), as Aura Wheel's picks
//! its type by its user's forme. Then everyone else's, with `runEvent`, which the event
//! runner (`event_runner.rs`) sorts: the user's own effects, as the abilities that turn
//! Normal moves into another type, and Liquid Voice, which makes sound moves Water. Each
//! comes from its effect's hook table ([`Hooks::modify_type`]; a move's own is
//! `moves::events`), and changes [`Usable::kind`], which everything that reads a move's
//! type reads from then on: the same-type bonus, effectiveness, immunity, the abilities
//! that absorb or draw a move of their type (`targets.rs` waits for the changed type
//! before it lets one draw the move), and the effects that boost a type. A type changed
//! by an ability that also powers the move up is marked on the move
//! ([`Usable::type_changer`]), as Showdown's `typeChangerBoosted`.
//!
//! In Champions only the user's ability and Electrify's condition (`moves/electrify.rs`)
//! answer the second part, at different priorities, so no two handlers can tie and the
//! event has no roll name ([`Battle::run_untied_event`]). The handlers write
//! nothing to the log. Struggle is typeless by then, as its own `onModifyMove` runs
//! before the second part, so no ability changes its type.

use std::ops::ControlFlow;

use crate::battle::Battle;
use crate::effects::Hooks;
use crate::event_runner;
use crate::moves::{self, Usable};
use crate::trace::Bearer;
use crate::{Effect, Handler, PokemonId, StepError};

/// How an effect changes the type of a move its user is about to use, and its priority:
/// higher goes first. A move's own handler runs alone, so its priority doesn't count.
#[derive(Clone, Copy)]
pub(crate) struct ModifyType {
    /// Showdown's `onModifyTypePriority`.
    pub priority: i8,
    /// Called with the move's user and the move, whose type it may change.
    pub run: fn(&Battle<'_>, PokemonId, &mut Usable),
}

/// Runs the move's own `onModifyType`, if it has one.
///
/// # Errors
///
/// None: the result is for the event runner's signature.
pub(crate) fn run_own(
    battle: &mut Battle<'_>,
    usable: &mut Usable,
    user: PokemonId,
) -> Result<(), StepError> {
    let Some(own) = moves::events(usable.id).modify_type else {
        return Ok(());
    };
    let holder = Bearer::Pokemon(user);
    battle.run_single_event(
        Effect::Move(usable.id),
        holder,
        Handler::ModifyType,
        |battle| {
            (own.run)(battle, user, usable);
            Ok(())
        },
    )
}

/// Runs everyone else's `onModifyType` for a move its user is about to use.
///
/// # Errors
///
/// If two handlers tie, which none ported can.
pub(crate) fn run_others(
    battle: &mut Battle<'_>,
    usable: &mut Usable,
    user: PokemonId,
) -> Result<(), StepError> {
    let hook = |hooks: &Hooks| hooks.modify_type.map(|hook| (hook.priority, hook.run));
    let found = event_runner::on_pokemon(battle, user, Handler::ModifyType, hook);
    battle.run_untied_event(found, |battle, handler| {
        (handler.hook)(battle, user, usable);
        Ok(ControlFlow::Continue(()))
    })
}
