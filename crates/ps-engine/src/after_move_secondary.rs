//! The `AfterMoveSecondary` event: what acts on the targets once an attack's hits are
//! done, as Showdown's `hitStepMoveHitLoop` asks after its last check for effects waiting
//! to act, unless Sheer Force took the move's side effects away (`attack.rs`). Freeze
//! thaws there when the attack thaws its target, as Scald does (`conditions/freeze.rs`).
//!
//! Showdown asks the move's own `onAfterMoveSecondary` first, alone, but no move in
//! Champions has one. Then, with `runEvent`, the effects of every target the last hit
//! reached, all in one list, through the event runner (`event_runner.rs`): each answers
//! [`Hooks::after_move_secondary`] from its own file, with Showdown's priority. No effect
//! in Champions has an `onSourceAfterMoveSecondary`, `onAllyAfterMoveSecondary`,
//! `onFoeAfterMoveSecondary` or `onAnyAfterMoveSecondary`, so only the targets' own are
//! collected.
//!
//! Handlers of two targets with the same Speed tie, as two frozen foes hit by Matcha
//! Gotcha do. Showdown shuffles them, and the tie is rolled, named after the use of the
//! move: `t3:p1a:matchagotcha:after-move-secondary:effect-order`. The harness gives
//! Showdown's shuffle the same name (`names.ts`).

use std::ops::ControlFlow;

use crate::attack::Attack;
use crate::battle::Battle;
use crate::effects::Hooks;
use crate::event_runner;
use crate::moves::Usable;
use crate::{Effect, EffectMoment, Handler, Moment, PokemonId, Question, RollId, Stage, StepError};

/// What an effect does once an attack that reached its holder is done, and its
/// priority: higher goes first.
#[derive(Clone, Copy)]
pub(crate) struct AfterMoveSecondary {
    /// Showdown's `onAfterMoveSecondaryPriority`.
    pub priority: i8,
    /// Called with the holder, the attack's user and the attack.
    pub run: fn(&mut Battle<'_>, PokemonId, PokemonId, &Usable) -> Result<(), StepError>,
}

/// Runs the `AfterMoveSecondary` event once `attack` is done with `targets`, the
/// Pokémon its last hit reached.
///
/// # Errors
///
/// If a handler returns one, or a roll can't be made.
pub(crate) fn run(
    battle: &mut Battle<'_>,
    attack: &Attack<'_>,
    targets: &[PokemonId],
) -> Result<(), StepError> {
    let hook = |hooks: &Hooks| {
        hooks
            .after_move_secondary
            .map(|hook| (hook.priority, hook.run))
    };
    let mut found = Vec::new();
    for &target in targets {
        found.extend(event_runner::on_pokemon(
            battle,
            target,
            Handler::AfterMoveSecondary,
            hook,
        ));
    }
    let name = RollId {
        turn: battle.state.turn(),
        moment: Moment::Effect(EffectMoment {
            user: attack.position,
            effect: Effect::Move(attack.usable.id).name(),
            target: None,
            hit: None,
            stage: Some(Stage::AfterMoveSecondary),
        }),
        occurrence: attack.occurrence,
        question: Question::EffectOrder,
    };
    battle.run_event(name, found, |battle, handler| {
        let holder = handler
            .pokemon()
            .expect("only a Pokémon's effects are collected");
        (handler.hook)(battle, holder, attack.user, attack.usable)?;
        Ok(ControlFlow::Continue(()))
    })
}
