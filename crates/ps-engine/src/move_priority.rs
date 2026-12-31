//! A move's priority as moves are put in order: Showdown's `FractionalPriority` and
//! `ModifyPriority` events, run by the event runner (`event_runner.rs`).
//!
//! `FractionalPriority` is asked once for each move as choices are made, in the order
//! the moves were chosen, as Showdown's queue resolves each action (`resolveAction`),
//! and the fraction it gives is kept for the turn. It starts from 0, not the move's
//! priority, and each handler that answers replaces it: Stall's lowers it, then Quick
//! Draw's, with a lower priority, can raise it on a roll for a move that isn't a status move
//! (`effects/abilities/quickdraw.rs`), and Quick Claw's, lower still, on a roll of its own
//! if nothing raised it yet (`effects/items/quickclaw.rs`). It's asked for a recharge
//! too, which Showdown asks with its Recharge move. That move has no data, so it has no
//! category: it isn't a status move, and Quick Draw rolls for it.
//!
//! `ModifyPriority` is asked each time the moves still to come are sorted, as Showdown's
//! `getActionSpeed` asks it, from the move's own priority, as Prankster raises a status
//! move's. Showdown asks the move's own `onModifyPriority` first, alone, with
//! `singleEvent`, as Grassy Glide's raises it on Grassy Terrain. A recharge has no move, and no ported handler changes its
//! priority of 0, so it isn't asked.
//!
//! Each comes from its effect's hook table ([`Hooks::fractional_priority`],
//! [`Hooks::modify_priority`]); the runner collects the user's own, its side's
//! conditions' and the field's. Like Showdown's `runEvent`, a handler that answers 0
//! ends the event. No ported handlers of either event can tie: a Pokémon's ability and
//! item have different priorities in `FractionalPriority`, and only an ability answers
//! `ModifyPriority`. So neither event has a roll name ([`Battle::run_untied_event`]),
//! and the harness records Showdown's shuffle in them as unnamed (`names.ts`).
//!
//! Showdown keeps the priority last worked out on the move, which Psychic Terrain reads
//! as the move hits ([`as_used`]); the engine works it out again there, from the same
//! handlers, without the trace. The two differ only if the user's handlers changed
//! between the last sort and the hit, as if it lost or gained Prankster partway through
//! the turn, as Trace could if it copied Prankster between the two; no scenario reaches
//! that, so it's left until one does.

use std::ops::ControlFlow;

use ps_data::Move;

use crate::battle::Battle;
use crate::effects::Hooks;
use crate::event_runner::{self, Found};
use crate::moves::{self, Usable};
use crate::trace::Bearer;
use crate::use_move::Chosen;
use crate::{
    Arg, Effect, EffectMoment, Handler, Moment, MoveId, PokemonId, Question, RollId, StepError,
};

/// What an effect makes of the fraction of priority its holder's move gets this turn,
/// and its priority: higher goes first.
#[derive(Clone, Copy)]
pub(crate) struct FractionalPriority {
    /// Showdown's `onFractionalPriorityPriority`.
    pub priority: i8,
    /// Called with the Pokémon whose move it is, what it chose and the fraction so far,
    /// in tenths. It gives the new fraction, or `None` to leave it.
    pub run: FractionalRun,
}

/// A [`FractionalPriority`] hook's function.
pub(crate) type FractionalRun =
    fn(&mut Battle<'_>, PokemonId, Chosen, i8) -> Result<Option<i8>, StepError>;

/// How an effect changes the priority of its holder's move, and its priority: higher
/// goes first. It changes nothing else, so it can be asked again without the trace.
#[derive(Clone, Copy)]
pub(crate) struct ModifyPriority {
    /// Showdown's `onModifyPriorityPriority`.
    pub priority: i8,
    /// Called with the Pokémon whose move it is, the move and the priority so far. It
    /// gives the new priority, or `None` to leave it.
    pub run: ModifyRun,
}

/// A [`ModifyPriority`] hook's function.
pub(crate) type ModifyRun = fn(&Battle<'_>, PokemonId, &Move, i8) -> Option<i8>;

/// The fraction a Pokémon's move this turn adds to its priority, in tenths: Showdown's
/// `FractionalPriority` event, asked once as choices are made, for what it chose.
///
/// # Errors
///
/// If a handler returns one, or a roll can't be made.
pub(crate) fn fractional(
    battle: &mut Battle<'_>,
    user: PokemonId,
    chosen: Chosen,
) -> Result<i8, StepError> {
    let hook = |hooks: &Hooks| {
        hooks
            .fractional_priority
            .map(|hook| (hook.priority, hook.run))
    };
    let found = handlers(battle, user, Handler::FractionalPriority, hook);
    let mut fraction = 0;
    battle.run_untied_event(found, |battle, handler| {
        Ok(match (handler.hook)(battle, user, chosen, fraction)? {
            Some(answer) => {
                fraction = answer;
                end_if_zero(answer)
            }
            None => ControlFlow::Continue(()),
        })
    })?;
    Ok(fraction)
}

/// Rolls for an effect that may let its holder's move go first in its priority this
/// turn, as Quick Claw and Quick Draw do, and says so if it does:
/// `-activate|p1a: Slowbro|ability: Quick Draw`. The roll is named after the holder and
/// the effect, `t3:p1a:quickdraw:activates`, with `#2` for a second in the turn, as for
/// the move Instruct adds.
///
/// # Errors
///
/// If the roll can't be made.
pub(crate) fn rolls_to_go_first(
    battle: &mut Battle<'_>,
    holder: PokemonId,
    effect: Effect,
    numerator: u32,
    denominator: u32,
) -> Result<bool, StepError> {
    let user = battle
        .state
        .position(holder)
        .expect("a Pokémon choosing a move is on the field");
    let name = RollId {
        turn: battle.state.turn(),
        moment: Moment::Effect(EffectMoment {
            user,
            effect: effect.name(),
            target: None,
            hit: None,
            stage: None,
        }),
        occurrence: battle.count_use(user, effect.name()),
        question: Question::Activates,
    };
    if !battle.dice.chance(name, numerator, denominator)? {
        return Ok(false);
    }
    battle.add_activate(holder, Arg::Effect(effect));
    Ok(true)
}

/// A Pokémon's move's priority as the moves are sorted: Showdown's `ModifyPriority`
/// event, with each handler that runs in the trace.
///
/// # Errors
///
/// If two handlers tie, which none ported can.
pub(crate) fn modified(
    battle: &mut Battle<'_>,
    user: PokemonId,
    id: MoveId,
) -> Result<i8, StepError> {
    let data = battle.patch.moves[id.as_str()];
    let mut priority = data.priority;
    if let Some(own) = own(id) {
        let effect = Effect::Move(id);
        let holder = Bearer::Pokemon(user);
        battle.run_single_event(effect, holder, Handler::ModifyPriority, |battle| {
            priority = (own.run)(battle, user, data, priority).unwrap_or(priority);
            Ok(())
        })?;
    }
    let found = handlers(battle, user, Handler::ModifyPriority, modify_hook);
    battle.run_untied_event(found, |battle, handler| {
        Ok(modify(battle, handler, user, data, &mut priority))
    })?;
    Ok(priority)
}

/// The priority `user`'s move has as it's used: the one Magic Bounce's holder sent back
/// has that of the move it bounced (`bounced_move.rs`), and one used from inside
/// another, as by Copycat, that of the move that called it, which is the move its action
/// was for, as Showdown copies its active move's.
pub(crate) fn of_use(battle: &Battle<'_>, user: PokemonId, usable: &Usable) -> i8 {
    usable.bounced.map_or_else(
        || as_used(battle, user, usable.source.unwrap_or(usable.id)),
        |bounced| bounced.priority,
    )
}

/// A move's priority as Showdown last worked it out for its user, read as it hits, as
/// Psychic Terrain does: [`modified`]'s handlers, asked again in the same order without
/// the trace.
pub(crate) fn as_used(battle: &Battle<'_>, user: PokemonId, id: MoveId) -> i8 {
    let data = battle.patch.moves[id.as_str()];
    let mut priority = data.priority;
    if let Some(own) = own(id) {
        priority = (own.run)(battle, user, data, priority).unwrap_or(priority);
    }
    let mut found = handlers(battle, user, Handler::ModifyPriority, modify_hook);
    found.sort_by_key(|found| found.place);
    for handler in &found {
        if modify(battle, handler, user, data, &mut priority).is_break() {
            break;
        }
    }
    priority
}

/// A move's own `ModifyPriority` hook, if it has one.
fn own(id: MoveId) -> Option<ModifyPriority> {
    moves::events(id).modify_priority
}

/// Picks a `ModifyPriority` hook out of a hook table.
fn modify_hook(hooks: &Hooks) -> Option<(i8, ModifyRun)> {
    hooks.modify_priority.map(|hook| (hook.priority, hook.run))
}

/// Asks one `ModifyPriority` handler, keeping its answer.
fn modify(
    battle: &Battle<'_>,
    handler: &Found<ModifyRun>,
    user: PokemonId,
    data: &Move,
    priority: &mut i8,
) -> ControlFlow<()> {
    match (handler.hook)(battle, user, data, *priority) {
        Some(answer) => {
            *priority = answer;
            end_if_zero(answer)
        }
        None => ControlFlow::Continue(()),
    }
}

/// Showdown's `runEvent` stops at the first handler that answers a falsy value.
fn end_if_zero(answer: i8) -> ControlFlow<()> {
    if answer == 0 {
        ControlFlow::Break(())
    } else {
        ControlFlow::Continue(())
    }
}

/// The handlers of the user's own effects, its side's conditions and the field's.
fn handlers<T>(
    battle: &Battle<'_>,
    user: PokemonId,
    handler: Handler,
    hook: impl Fn(&Hooks) -> Option<(i8, T)> + Copy,
) -> Vec<Found<T>> {
    let mut found = event_runner::on_pokemon(battle, user, handler, hook);
    found.extend(event_runner::on_side(
        &battle.state,
        user.side,
        handler,
        hook,
    ));
    found.extend(event_runner::on_field(&battle.state, handler, hook));
    found
}
