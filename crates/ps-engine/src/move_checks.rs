//! The checks that can stop a move as its user goes to use it: Showdown's `BeforeMove`
//! event for the user's conditions, then, once the log says the move was used, the
//! move's own `onTry` and `PrepareHit` (`use_move.rs` runs them in that order).
//!
//! `BeforeMove` runs through the event runner (`event_runner.rs`): the user's own
//! handlers ([`Hooks::before_move`]: its status's, its conditions', its ability's and
//! item's), its foes' `onFoeBeforeMove` ([`Hooks::foe_before_move`]), its side's
//! conditions' and the field's, each from its effect's own file with Showdown's
//! priority. By those priorities: Chilly Reception's mark tells its joke
//! (`moves/chillyreception.rs`, 100), then sleep (`conditions/sleep.rs`, 10), a flinch
//! (`conditions/flinch.rs`, 8), Disable (`moves/disable.rs`, 7), Throat Chop
//! (`moves/throatchop.rs`, 6), Gravity (`moves/gravity.rs`, 6, after Throat Chop as a
//! field condition sorts with a Speed of 0), Taunt (`moves/taunt.rs`, 5), a foe's
//! Imprison (`moves/imprison.rs`, 4), confusion (`conditions/confusion.rs`, 3),
//! paralysis (`paralysis.rs`, 1), then a Choice item's lock
//! (`conditions/choicelock.rs`, 0). The first that stops the move ends the event, as
//! Showdown's `runEvent` stops at the first `false`. A move stopped there takes no PP.
//! Recharging is stopped by its own action before any of this (`recharge.rs`).
//!
//! Two handlers can tie, as two foes' Imprison of the same Speed do: the tie is rolled
//! as `t3:p1a:nastyplot:before-move:effect-order`, named after the use the move would
//! be, as Showdown's shuffle is named by the harness (`names.ts`).

use std::ops::ControlFlow;

use crate::battle::Battle;
use crate::effects::Hooks;
use crate::event_runner;
use crate::moves::{self, Usable};
use crate::status_guards::Refusal;
use crate::trace::Bearer;
use crate::{
    Effect, EffectMoment, Handler, Moment, MoveId, PokemonId, Position, Question, RollId, Stage,
    StepError, Tag,
};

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
    for foe in battle.foes(user) {
        found.extend(event_runner::on_pokemon(
            battle,
            foe,
            Handler::FoeBeforeMove,
            |hooks| hooks.foe_before_move.map(|hook| (hook.priority, hook.run)),
        ));
    }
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
    let effect = Effect::Move(id).name();
    let name = RollId {
        turn: battle.state.turn(),
        moment: Moment::Effect(EffectMoment {
            user: position,
            effect,
            target: None,
            hit: None,
            stage: Some(Stage::BeforeMove),
        }),
        occurrence: battle.next_use(position, effect),
        question: Question::EffectOrder,
    };
    let mut stopped = false;
    battle.run_event(name, found, |battle, handler| {
        stopped = !(handler.hook)(battle, handler.holder, user, id)?;
        Ok(if stopped {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        })
    })?;
    Ok(stopped)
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
