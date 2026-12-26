//! The `TryHit` event: what stops a move at a target it's about to hit, before the
//! target's types are checked. Showdown asks it as the second of the steps that decide
//! which targets a move reaches (`hit_steps.rs`), of all the targets left at once, and
//! Perish Song asks it of each Pokémon it would reach (`moves/perishsong.rs`).
//!
//! The event runner (`event_runner.rs`) collects each target's handlers as Showdown's
//! `findEventHandlers` does: the target's own `onTryHit` ([`Hooks::try_hit`]), its side's
//! conditions' and the field's, each from its effect's own file with Showdown's priority:
//! the side guards' at 4 (`moves/side_guard.rs`), as is Psychic Terrain's
//! (`conditions/terrain.rs`), Protect's and its copies' at 3 (`moves/protect.rs`), and
//! abilities' at 0, as Sturdy's for a one-hit knockout move or Volt Absorb's for an
//! Electric one (`effects/abilities/`). Showdown would also ask the target's allies'
//! `onAllyTryHit`, its foes' `onFoeTryHit`, anyone's `onAnyTryHit` and the user's
//! `onSourceTryHit`, but nothing in Champions has them. The move's own `onTryHit` isn't
//! one of these handlers: Showdown runs it on its own, as the move hits, after accuracy
//! (`status_move.rs`).
//!
//! Unlike most events, Showdown doesn't shuffle this one's ties: it sorts the handlers
//! with `compareLeftToRightOrder`, by order and priority, then by the target's place in
//! the list, keeping tied handlers in the order they were found
//! ([`Battle::run_left_to_right_event_on_targets`]). So for a spread move, Psychic
//! Terrain answers for every target before Protect does for any, and Protect for every
//! target before any ability. A handler that stops the move at a target ends the event
//! for that target, and the event ends once the move is stopped at all of them.
//!
//! Showdown writes `-fail` if a handler answers `false` for every target, but no ported
//! handler answers that: each stops the move with `null`, or Protect's `NOT_FAIL`, having
//! said why.

use crate::battle::Battle;
use crate::effects::Hooks;
use crate::event_runner;
use crate::moves::Usable;
use crate::trace::Bearer;
use crate::{Effect, Handler, PokemonId, StepError};

/// What an effect does as a move is about to hit a target, and its priority: higher goes
/// first. Showdown's `onTryHit`.
#[derive(Clone, Copy)]
pub(crate) struct TryHit {
    /// Showdown's `onTryHitPriority`.
    pub priority: i8,
    /// Called with the effect's holder and the move at the target. It says whether the
    /// move goes on to hit the target, having said why not.
    pub run: fn(&mut Battle<'_>, Bearer, &mut MoveAtTarget<'_>) -> Result<bool, StepError>,
}

/// A move about to hit a target, as a `TryHit` handler sees it.
pub(crate) struct MoveAtTarget<'a> {
    /// The move.
    pub usable: &'a Usable,
    /// Its user.
    pub user: PokemonId,
    /// The target it's about to hit.
    pub target: PokemonId,
    /// Whether the move is to hit each of its targets once, as Dragon Darts can: a handler
    /// that stops it quietly turns this off, as Protect's sets Showdown's
    /// `move.smartTarget` to false.
    pub smart: &'a mut bool,
}

/// Runs the `TryHit` event for `user`'s move at `targets`, and gives back, for each
/// target, the effect that stopped the move there, or `None` if the move goes on to hit
/// it.
///
/// # Errors
///
/// If a handler returns one.
pub(crate) fn run(
    battle: &mut Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    targets: &[PokemonId],
    smart: &mut bool,
) -> Result<Vec<Option<Effect>>, StepError> {
    let mut found = Vec::new();
    for (index, &target) in targets.iter().enumerate() {
        let own = |hooks: &Hooks| hooks.try_hit.map(|hook| (hook.priority, hook.run));
        let handlers = event_runner::on_pokemon(battle, target, Handler::TryHit, own)
            .into_iter()
            .chain(event_runner::on_side(
                &battle.state,
                target.side,
                Handler::TryHit,
                own,
            ))
            .chain(event_runner::on_field(&battle.state, Handler::TryHit, own));
        found.extend(handlers.map(|handler| (index, handler)));
    }
    let mut stopped_by = vec![None; targets.len()];
    battle.run_left_to_right_event_on_targets(targets.len(), found, |battle, index, handler| {
        let mut at = MoveAtTarget {
            usable,
            user,
            target: targets[index],
            smart: &mut *smart,
        };
        let goes_on = (handler.hook)(battle, handler.holder, &mut at)?;
        if !goes_on {
            stopped_by[index] = Some(handler.effect);
        }
        Ok(goes_on)
    })?;
    Ok(stopped_by)
}

/// Whether the `TryHit` event, asked of `target` alone, stops `user`'s move there,
/// having said why, as Perish Song asks it (`moves/perishsong.rs`).
///
/// # Errors
///
/// If a handler returns one.
pub(crate) fn stops(
    battle: &mut Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    target: PokemonId,
) -> Result<bool, StepError> {
    Ok(run(battle, usable, user, &[target], &mut false)?[0].is_some())
}
