//! The `MoveAborted` event: what acts once a Pokémon's move has been stopped before it
//! was used, as by paralysis or a flinch, as Showdown's `runMove` asks right after a
//! `BeforeMove` that stopped it (`move_checks.rs`).
//!
//! It runs through the event runner (`event_runner.rs`), with the user's own handlers
//! ([`Hooks::move_aborted`]: its status's, its conditions', its ability's and item's),
//! its side's conditions' and the field's, each called with the user and the move it
//! would have used. Showdown's `runEvent` here isn't given the move as its effect to add,
//! so the move's own handler, if it had one, wouldn't run. So far a two-turn move's charge
//! ends there (`two_turn.rs`), and so does Charge, for an Electric move
//! (`moves/charge.rs`).
//!
//! Ties are settled by the roll named after the use the move would have been, as
//! `BeforeMove`'s are, such as `t3:p1a:phantomforce:move-aborted:effect-order`, whose
//! value names each tied handler by its holder's position and its effect; the harness
//! names Showdown's shuffle the same way (`names.ts`).

use std::ops::ControlFlow;

use crate::battle::Battle;
use crate::effects::Hooks;
use crate::event_runner;
use crate::trace::Bearer;
use crate::{
    Effect, EffectMoment, Handler, Moment, MoveId, PokemonId, Position, Question, RollId, Stage,
    StepError,
};

/// What an effect does once its holder's move was stopped before it was used, and its
/// priority: higher goes first.
#[derive(Clone, Copy)]
pub(crate) struct MoveAborted {
    /// Showdown's `onMoveAbortedPriority`.
    pub priority: i8,
    /// Called with the effect's holder, the move's user and the move.
    pub run: fn(&mut Battle<'_>, Bearer, PokemonId, MoveId) -> Result<(), StepError>,
}

/// Runs the `MoveAborted` event for `user`'s move `id`, stopped before it was used, at
/// `position`.
///
/// # Errors
///
/// If a handler returns one, or a tie can't be settled.
pub(crate) fn run(
    battle: &mut Battle<'_>,
    user: PokemonId,
    position: Position,
    id: MoveId,
) -> Result<(), StepError> {
    let hook = |hooks: &Hooks| hooks.move_aborted.map(|hook| (hook.priority, hook.run));
    let mut found = event_runner::on_pokemon(battle, user, Handler::MoveAborted, hook);
    found.extend(event_runner::on_side(
        &battle.state,
        user.side,
        Handler::MoveAborted,
        hook,
    ));
    found.extend(event_runner::on_field(
        &battle.state,
        Handler::MoveAborted,
        hook,
    ));
    let effect = Effect::Move(id).name();
    let name = RollId {
        turn: battle.state.turn(),
        moment: Moment::Effect(EffectMoment {
            user: position,
            effect,
            target: None,
            hit: None,
            stage: Some(Stage::MoveAborted),
        }),
        occurrence: battle.next_use(position, effect),
        question: Question::EffectOrder,
    };
    battle.run_event(name, found, |battle, handler| {
        (handler.hook)(battle, handler.holder, user, id)?;
        Ok(ControlFlow::Continue(()))
    })
}
