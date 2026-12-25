//! The `TryPrimaryHit` event: the last moment before a move hits one of its targets, as
//! Showdown's `spreadMoveHit` asks it for each target, once the move's own `onTryHit` has
//! passed. An attack asks it before each hit's damage is worked out (`one_hit.rs`), and a
//! status move before it acts on its targets (`status_move.rs`). Showdown doesn't ask it
//! for a move aimed at the field or a side, and neither does the engine.
//!
//! The event runner (`event_runner.rs`) runs it, with the handlers of the target's
//! effects (`onTryPrimaryHit`, [`Hooks::try_primary_hit`]) and of the user's
//! (`onSourceTryPrimaryHit`, [`Hooks::source_try_primary_hit`]), each from its effect's
//! own hook table with Showdown's priority there. The user's act without answering, as a
//! gem is used up (priority 0). The target's substitute (priority -1, so after them) may
//! answer: it takes the hit instead, which leaves the target out of the rest of the hit,
//! or the move fails at it, as a status move does (`moves/substitute.rs`). Either answer
//! ends the event, as Showdown's falsy return value does (`HIT_SUBSTITUTE` is 0).
//!
//! A tie is named after the hit, such as `t3:p1a:tackle:p2a:primary-hit-order`, as the
//! harness names Showdown's shuffle there (`names.ts`). None can happen with what's
//! ported: a Pokémon has one item and one substitute, at different priorities. Showdown
//! also asks anyone's `onAnyTryPrimaryHit`, which only Aura Break has, and it isn't
//! ported.

use std::ops::ControlFlow;

use crate::Question;
use crate::battle::Battle;
use crate::damage::Hit;
use crate::effects::Hooks;
use crate::event_runner;
use crate::{Handler, PokemonId, StepError};

/// What an effect does as a move is about to hit a target, and its priority: higher goes
/// first.
#[derive(Clone, Copy)]
pub(crate) struct TryPrimaryHit {
    /// Showdown's `onTryPrimaryHitPriority` or `onSourceTryPrimaryHitPriority`.
    pub priority: i8,
    /// Called with the effect's holder and the hit; says whether the hit goes on.
    pub run: fn(&mut Battle<'_>, PokemonId, &Hit<'_>) -> Result<Struck, StepError>,
}

/// What a handler of `TryPrimaryHit`, or the whole event, says of a hit on one target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Struck {
    /// The move goes on to hit the target.
    Target,
    /// The target's substitute took the hit instead, as Showdown's `HIT_SUBSTITUTE`.
    Substitute,
    /// The move failed at the target, having said so, as Showdown's `null`.
    Failed,
}

/// Runs the `TryPrimaryHit` event for one target of a hit, and says what came of it.
///
/// # Errors
///
/// If a handler returns one, or a roll can't be made.
pub(crate) fn run(battle: &mut Battle<'_>, hit: &Hit<'_>) -> Result<Struck, StepError> {
    let mut found = event_runner::on_pokemon(battle, hit.target, Handler::TryPrimaryHit, |hooks| {
        hooks.try_primary_hit.map(|hook| (hook.priority, hook.run))
    });
    found.extend(event_runner::on_pokemon(
        battle,
        hit.user,
        Handler::SourceTryPrimaryHit,
        |hooks: &Hooks| {
            hooks
                .source_try_primary_hit
                .map(|hook| (hook.priority, hook.run))
        },
    ));
    let name = hit.roll(battle, Question::PrimaryHitOrder);
    let mut struck = Struck::Target;
    battle.run_event(name, found, |battle, handler| {
        let holder = handler
            .pokemon()
            .expect("only a Pokémon's effects answer it");
        struck = (handler.hook)(battle, holder, hit)?;
        Ok(if struck == Struck::Target {
            ControlFlow::Continue(())
        } else {
            ControlFlow::Break(())
        })
    })?;
    Ok(struck)
}
