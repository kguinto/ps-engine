//! The `AfterMove` event: what acts once a Pokémon has used a move, whether it worked
//! or not, as Showdown's `runMove` asks after `useMove`.
//!
//! Showdown asks it twice. First the move's own `onAfterMove`, with `singleEvent`, so
//! it runs alone, sorted with nothing ([`Battle::run_single_event`]); a move gives it in
//! its hook table (`moves::events`). Then everyone else's, with `runEvent`, which the
//! event runner (`event_runner.rs`) sorts: the user's own effects, as Charge's
//! condition ends after an Electric move (`moves/charge.rs`), its side's conditions and
//! the field's, each answering [`Hooks::after_move`] and called with the user and the
//! move as it was used, after `ModifyMove` changed it; and the effects of everyone on
//! the field with HP left, the user included, that act after anyone's move
//! ([`Hooks::any_after_move`], Showdown's `onAnyAfterMove`), as White Herb checks again.
//! Showdown finds the user's own handlers even if it has just lost the last of its HP,
//! but leaves out the `onAny` handlers of anyone with none, as the user of Struggle its
//! recoil knocked out; and it finds none of the user's, its side's or anyone's once both
//! the user and the target `runMove` picked have fainted, as after Explosion
//! (`event_holders.rs`). An ability or item whose holder has fainted or lost it by its
//! turn is passed over, as everywhere in the runner. Showdown's `onAllyAfterMove`,
//! `onFoeAfterMove` and `onSourceAfterMove` aren't given by any effect in Champions.
//!
//! Ties are settled by the roll named after the move's use, such as
//! `t3:p1a:bulletseed:after-move:effect-order`, whose value names each tied handler by
//! its holder's position and its effect; the harness names Showdown's shuffle the same
//! way (`names.ts`).

use std::ops::ControlFlow;

use crate::battle::Battle;
use crate::effects::{AnyHook, Hooks};
use crate::event_runner;
use crate::moves::{self, Usable};
use crate::trace::Bearer;
use crate::{Effect, Handler, PokemonId, RollId, StepError};

/// What an effect does once a move has been used, and its priority: higher goes first.
/// A move's own handler runs alone, so its priority doesn't count.
#[derive(Clone, Copy)]
pub(crate) struct AfterMove {
    /// Showdown's `onAfterMovePriority`.
    pub priority: i8,
    /// Called with the move's user and the move as it was used.
    pub run: fn(&mut Battle<'_>, PokemonId, &Usable) -> Result<(), StepError>,
}

/// One handler found for the event: one that acts after its holder's move, or one that
/// acts after anyone's, with the Pokémon it was found on, which it's called with.
#[derive(Clone, Copy)]
enum Found {
    Own(AfterMove),
    Any(AnyHook, PokemonId),
}

/// Runs the `AfterMove` event once `user` has used `usable` at `target`, the target
/// Showdown's `runMove` picked, settling ties with the roll `name`: the move's own
/// handler, then everyone else's. `target` is used only for the `isActive` check, as the
/// event's source: while it is still on the field, the user's handlers and everyone's
/// `onAny…` are found even after the user has fainted ([`Battle::event_holders`]).
///
/// # Errors
///
/// If a handler returns one, or a tie can't be settled.
pub(crate) fn run(
    battle: &mut Battle<'_>,
    name: RollId,
    user: PokemonId,
    target: Option<PokemonId>,
    usable: &Usable,
) -> Result<(), StepError> {
    if let Some(own) = moves::events(usable.id).after_move {
        battle.run_single_event(
            Effect::Move(usable.id),
            Bearer::Pokemon(user),
            Handler::AfterMove,
            |battle| (own.run)(battle, user, usable),
        )?;
    }
    let own = |hooks: &Hooks| {
        hooks
            .after_move
            .map(|hook| (hook.priority, Found::Own(hook)))
    };
    let holders = battle.event_holders(user, target);
    let mut found = Vec::new();
    if holders.own {
        found = event_runner::on_pokemon(battle, user, Handler::AfterMove, own);
    }
    for holder in holders.anyone() {
        let any = |hooks: &Hooks| {
            hooks
                .any_after_move
                .map(|hook| (hook.priority, Found::Any(hook, holder)))
        };
        found.extend(event_runner::on_pokemon(
            battle,
            holder,
            Handler::AnyAfterMove,
            any,
        ));
    }
    if holders.own {
        found.extend(event_runner::on_side(
            &battle.state,
            user.side,
            Handler::AfterMove,
            own,
        ));
    }
    found.extend(event_runner::on_field(
        &battle.state,
        Handler::AfterMove,
        own,
    ));
    battle.run_event(name, found, |battle, handler| {
        match handler.hook {
            Found::Own(hook) => (hook.run)(battle, user, usable)?,
            Found::Any(hook, holder) => (hook.run)(battle, holder, user)?,
        }
        Ok(ControlFlow::Continue(()))
    })
}
