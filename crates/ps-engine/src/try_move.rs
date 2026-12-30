//! The `TryMove` event: what may stop a move once the log says it was used, before its
//! user would faint for Explosion and before any target is checked, as Showdown's
//! `useMove` asks it after the move's own `onTryMove` (which `use_move.rs` runs alone
//! first, as Showdown's `singleEvent`).
//!
//! It runs through the event runner (`event_runner.rs`): the user's own handlers
//! ([`Hooks::try_move`]: its status's, its conditions', its ability's and item's), the
//! effects of the user's foes that check their foes' moves ([`Hooks::foe_try_move`],
//! Showdown's `onFoeTryMove`), the effects of everyone on the field that check anyone's
//! move, of those with HP left (`event_holders.rs`) ([`Hooks::any_try_move`], Showdown's
//! `onAnyTryMove`), the user's side's conditions' and the field's, each from its
//! effect's own file with Showdown's priority. So far Damp's holders stop a move that
//! blows its user up (`effects/abilities/damp.rs`, priority 0), the holders of an
//! ability such as Armor Tail stop a foe's move with raised priority aimed at their side
//! (`effects/abilities/priority_guard.rs`, priority 0), and then, if nothing stopped it,
//! Metronome's condition counts the move (`conditions/metronome.rs`, priority -2). The
//! first handler that stops the move ends the event, as Showdown's `runEvent` stops at
//! the first falsy answer.
//!
//! Each handler is given the move's target as Showdown passes it to this event: the
//! last of the Pokémon the move is aimed at, or whom its `move` line names if there are
//! none.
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
    /// Showdown's `onTryMovePriority`, `onFoeTryMovePriority` or
    /// `onAnyTryMovePriority`.
    pub priority: i8,
    /// Called with the effect's holder, the move's user, its target (see the module's
    /// doc) and the move. It says whether the move goes on, having said why not.
    pub run: TryMoveRun,
}

/// A [`TryMove`] hook's function.
pub(crate) type TryMoveRun =
    fn(&mut Battle<'_>, Bearer, PokemonId, Option<PokemonId>, &Usable) -> Result<bool, StepError>;

/// Runs the `TryMove` event for `user`'s move at `target`, settling ties with the roll
/// `name`, and says whether the move goes on.
///
/// # Errors
///
/// If a handler returns one, or a tie can't be settled.
pub(crate) fn run(
    battle: &mut Battle<'_>,
    user: PokemonId,
    target: Option<PokemonId>,
    usable: &Usable,
    name: RollId,
) -> Result<bool, StepError> {
    let own = |hooks: &Hooks| hooks.try_move.map(|hook| (hook.priority, hook.run));
    let holders = battle.event_holders(user, target);
    let mut found = Vec::new();
    if holders.own {
        found = event_runner::on_pokemon(battle, user, Handler::TryMove, own);
    }
    for holder in holders.anyone() {
        if holder.side != user.side {
            let foe = |hooks: &Hooks| hooks.foe_try_move.map(|hook| (hook.priority, hook.run));
            found.extend(event_runner::on_pokemon(
                battle,
                holder,
                Handler::FoeTryMove,
                foe,
            ));
        }
        let any = |hooks: &Hooks| hooks.any_try_move.map(|hook| (hook.priority, hook.run));
        found.extend(event_runner::on_pokemon(
            battle,
            holder,
            Handler::AnyTryMove,
            any,
        ));
    }
    if holders.own {
        found.extend(event_runner::on_side(
            &battle.state,
            user.side,
            Handler::TryMove,
            own,
        ));
    }
    found.extend(event_runner::on_field(&battle.state, Handler::TryMove, own));
    let mut goes_on = true;
    battle.run_event(name, found, |battle, handler| {
        goes_on = (handler.hook)(battle, handler.holder, user, target, usable)?;
        Ok(if goes_on {
            ControlFlow::Continue(())
        } else {
            ControlFlow::Break(())
        })
    })?;
    Ok(goes_on)
}
