//! The checks that can stop a move as its user goes to use it: Showdown's `BeforeMove`
//! event for the user's conditions, then, once the log says the move was used, the
//! move's own `onTry` and `PrepareHit` (`use_move.rs` runs them in that order).
//!
//! In `BeforeMove`, by Showdown's priorities: first the handlers that answer through
//! the event runner (`event_runner.rs`), each from its effect's hook table
//! ([`Hooks::before_move`]), as Chilly Reception's mark tells its joke
//! (`moves/chillyreception.rs`, 100). The runner collects the user's own, its side's
//! conditions' and the field's; no handler of a foe answers through it yet. Only the
//! mark does so far, and only one can be on a Pokémon, so nothing there can tie and the
//! event has no roll name ([`Battle::run_untied_event`]). Then, still checked here by
//! hand, all with lower priorities than the runner's: sleep (`conditions/sleep.rs`,
//! 10), a flinch (8), Disable (`moves/disable.rs`, 7), Throat Chop
//! (`moves/throatchop.rs`, 6), Gravity (`moves/gravity.rs`, 6, after Throat Chop as a
//! field condition sorts with a Speed of 0), Taunt (`moves/taunt.rs`, 5), a foe's
//! Imprison (`moves/imprison.rs`, 4), confusion (`conditions/confusion.rs`, 3), then
//! paralysis (`paralysis.rs`, 1). The first that stops the move ends the event, as
//! Showdown's `runEvent` stops at the first `false`. A move stopped there takes no PP.

use std::ops::ControlFlow;

use crate::battle::Battle;
use crate::conditions::{Flinch, confusion, sleep};
use crate::effects::Hooks;
use crate::event_runner;
use crate::moves::{self, Usable};
use crate::paralysis;
use crate::status_guards::Refusal;
use crate::trace::Bearer;
use crate::{Arg, Effect, Handler, MoveId, PokemonId, Position, StepError, Tag};

/// What an effect does as its holder is about to use a move, and its priority: higher goes
/// first.
#[derive(Clone, Copy)]
pub(crate) struct BeforeMove {
    /// Showdown's `onBeforeMovePriority`.
    pub priority: i8,
    /// Called with the effect's holder, the move's user and the move. It says whether the
    /// move goes on, having said why not.
    pub run: fn(&mut Battle<'_>, Bearer, PokemonId, MoveId) -> Result<bool, StepError>,
}

/// Whether something stops a Pokémon's move before it's used, saying so: Showdown's
/// `BeforeMove`.
///
/// # Errors
///
/// If a handler returns one, or a roll can't be made.
pub(crate) fn stopped_before(
    battle: &mut Battle<'_>,
    user: PokemonId,
    position: Position,
    id: MoveId,
) -> Result<bool, StepError> {
    let hook = |hooks: &Hooks| hooks.before_move.map(|hook| (hook.priority, hook.run));
    let mut found = event_runner::on_pokemon(battle, user, Handler::BeforeMove, hook);
    found.extend(event_runner::on_side(
        &battle.state,
        user.side,
        Handler::BeforeMove,
        hook,
    ));
    found.extend(event_runner::on_field(
        &battle.state,
        Handler::BeforeMove,
        hook,
    ));
    let mut stopped = false;
    battle.run_untied_event(found, |battle, handler| {
        stopped = !(handler.hook)(battle, handler.holder, user, id)?;
        Ok(if stopped {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        })
    })?;
    Ok(stopped
        || sleep::stops_move(battle, user)
        || flinched(battle, user)
        || moves::disable::stops_move(battle, user, id)
        || moves::throatchop::stops_move(battle, user, id)
        || moves::gravity::stops_move(battle, user, id)
        || moves::taunt::stops_move(battle, user, id)
        || moves::imprison::stops_move(battle, user, id)
        || confusion::stops_move(battle, user, position)?
        || paralysis::stops_move(battle, user, position)?)
}

/// Whether a move passes its own check that it can be used at all, as Showdown's `onTry`
/// for it, such as Rest's or Counter's. One that fails loudly says `-fail`.
pub(crate) fn passes_own_check(
    battle: &mut Battle<'_>,
    usable: &Usable,
    user: PokemonId,
) -> Result<bool, StepError> {
    let try_use = usable
        .hooks
        .and_then(|hooks| hooks.try_use)
        .or_else(|| usable.attack.and_then(|hooks| hooks.try_use));
    let Some(try_use) = try_use else {
        return Ok(true);
    };
    battle.trace_handler(Effect::Move(usable.id), Bearer::Pokemon(user), Handler::Try);
    let refusal = try_use(battle, user);
    passes(battle, user, refusal)
}

/// Whether a move's `onTry` let it go on, saying `-fail` and marking the move `[still]`
/// if it failed loudly, as Showdown does for `false`.
pub(crate) fn passes(
    battle: &mut Battle<'_>,
    user: PokemonId,
    refusal: Option<Refusal>,
) -> Result<bool, StepError> {
    match refusal {
        None => Ok(true),
        Some(Refusal::Quiet) => Ok(false),
        Some(Refusal::Loud) => {
            battle.add_fail(user);
            battle.attr_last_move(Tag::Still, None)?;
            Ok(false)
        }
    }
}

/// A flinch stops a move before PP is taken, and before effects that act after a move,
/// saying so: Showdown's `BeforeMove` for it. Says whether it did.
fn flinched(battle: &mut Battle<'_>, user: PokemonId) -> bool {
    if battle
        .state
        .pokemon(user)
        .volatiles()
        .get::<Flinch>()
        .is_none()
    {
        return false;
    }
    battle.add_cant(user, Arg::Text("flinch".into()));
    true
}

/// Whether the move can go ahead, by its own check (`moves::prepare_hit`), as Showdown's
/// `PrepareHit`: if not, it fails, with `-fail` and `[still]`.
///
/// # Errors
///
/// If the move's check can't be made.
pub(crate) fn prepared(
    battle: &mut Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    occurrence: u8,
) -> Result<bool, StepError> {
    let Some(prepare) = moves::prepare_hit(usable.id) else {
        return Ok(true);
    };
    if prepare(battle, user, usable.id, occurrence)? {
        return Ok(true);
    }
    battle.add_fail(user);
    battle.attr_last_move(Tag::Still, None)?;
    Ok(false)
}
