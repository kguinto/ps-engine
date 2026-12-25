//! The `TryMove` event: what may stop a move once the log says it was used, before its
//! user would faint for Explosion and before any target is checked, as Showdown's
//! `useMove` asks it after the move's own `onTryMove` (which `use_move.rs` runs alone
//! first, as Showdown's `singleEvent`).
//!
//! It runs through the event runner (`event_runner.rs`): the user's own handlers
//! ([`Hooks::try_move`]: its status's, its conditions', its ability's and item's), the
//! effects of everyone on the field that check anyone's move ([`Hooks::any_try_move`],
//! Showdown's `onAnyTryMove`), the user's side's conditions' and the field's, each from
//! its effect's own file with Showdown's priority. So far Damp's holders stop a move that
//! blows its user up (`effects/abilities/damp.rs`, priority 0), and then, if nothing
//! stopped it, Metronome's condition counts the move (`conditions/metronome.rs`,
//! priority -2). The first handler that stops the move ends the event, as Showdown's
//! `runEvent` stops at the first falsy answer.
//!
//! Ties are settled by the roll named after the move's use, such as
//! `t3:p1a:explosion:try-move:effect-order`, whose value names each tied handler by its
//! holder's position and its effect, as two Damp holders of the same Speed tie; the
//! harness names Showdown's shuffle the same way (`names.ts`).

use std::ops::ControlFlow;

use crate::battle::Battle;
use crate::effects::Hooks;
use crate::event_runner;
use crate::moves::Usable;
use crate::trace::Bearer;
use crate::{Handler, PokemonId, RollId, StepError};

/// What an effect does as a move is about to be used, and its priority: higher goes
/// first.
#[derive(Clone, Copy)]
pub(crate) struct TryMove {
    /// Showdown's `onTryMovePriority` or `onAnyTryMovePriority`.
    pub priority: i8,
    /// Called with the effect's holder, the move's user and the move. It says whether the
    /// move goes on, having said why not.
    pub run: fn(&mut Battle<'_>, Bearer, PokemonId, &Usable) -> Result<bool, StepError>,
}

/// Runs the `TryMove` event for `user`'s move, settling ties with the roll `name`, and
/// says whether the move goes on.
///
/// # Errors
///
/// If a handler returns one, or a tie can't be settled.
pub(crate) fn run(
    battle: &mut Battle<'_>,
    user: PokemonId,
    usable: &Usable,
    name: RollId,
) -> Result<bool, StepError> {
    let own = |hooks: &Hooks| hooks.try_move.map(|hook| (hook.priority, hook.run));
    let mut found = event_runner::on_pokemon(battle, user, Handler::TryMove, own);
    for (_, holder) in battle.state.active() {
        if battle.fainted(holder) {
            continue;
        }
        let any = |hooks: &Hooks| hooks.any_try_move.map(|hook| (hook.priority, hook.run));
        found.extend(event_runner::on_pokemon(
            battle,
            holder,
            Handler::AnyTryMove,
            any,
        ));
    }
    found.extend(event_runner::on_side(
        &battle.state,
        user.side,
        Handler::TryMove,
        own,
    ));
    found.extend(event_runner::on_field(&battle.state, Handler::TryMove, own));
    let mut goes_on = true;
    battle.run_event(name, found, |battle, handler| {
        goes_on = (handler.hook)(battle, handler.holder, user, usable)?;
        Ok(if goes_on {
            ControlFlow::Continue(())
        } else {
            ControlFlow::Break(())
        })
    })?;
    Ok(goes_on)
}
