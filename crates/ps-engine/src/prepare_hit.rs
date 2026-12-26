//! The `PrepareHit` event: the last check before a move's targets are checked one by
//! one, as Showdown's `trySpreadMoveHit` asks it (and `tryMoveHit`, for a move aimed at
//! the field or a side), once Showdown knows whether the move is a spread move.
//!
//! Showdown asks it twice. First the move's own `onPrepareHit`, with `singleEvent`, so
//! it runs alone, sorted with nothing ([`Battle::run_single_event`]): Protect's checks
//! its counter (`conditions/stall.rs`), and Fling's finds the item it throws and may
//! change the move (`moves/fling.rs`). If that fails, the move fails, with `-fail` and
//! `[still]`, and the second isn't asked. Then everyone else's, with `runEvent`, which
//! the event runner (`event_runner.rs`) sorts: the user's own effects, its side's
//! conditions and the field's, each from its effect's hook table
//! ([`Hooks::prepare_hit`]), and each may change the move for the rest of its use, as
//! Parental Bond makes it hit twice (`effects/abilities/parentalbond.rs`). No ported
//! handler of the second fails the move, so they give no answer.
//!
//! Showdown asks the second alone too as a two-turn move starts charging, so Protean
//! changes its user's type then (`two_turn.rs`).
//!
//! Only abilities answer the second among the effects ported, and a Pokémon has one, so
//! nothing there can tie and the event has no roll name ([`Battle::run_untied_event`]);
//! the harness records Showdown's shuffle in it as unnamed (`names.ts`). Showdown also
//! asks the target's `onSourcePrepareHit` and anyone's `onAnyPrepareHit`, which no
//! effect in Champions has. Future Sight's hit, which Showdown sends through
//! `trySpreadMoveHit` too, isn't asked (`moves/futuresight.rs`): no ported handler
//! answers for a move that strikes later.

use std::ops::ControlFlow;

use crate::battle::Battle;
use crate::effects::Hooks;
use crate::event_runner;
use crate::moves::{self, Usable};
use crate::trace::Bearer;
use crate::{Effect, Handler, PokemonId, StepError, Tag};

/// What an effect does as its holder's move gets ready to hit, and its priority: higher
/// goes first.
#[derive(Clone, Copy)]
pub(crate) struct PrepareHit {
    /// Showdown's `onPrepareHitPriority`.
    pub priority: i8,
    /// Called with the effect's holder, the move's user, the move, which it may change,
    /// and whether the move is a spread move.
    pub run: fn(&mut Battle<'_>, Bearer, PokemonId, &mut Usable, bool) -> Result<(), StepError>,
}

/// Runs the `PrepareHit` event for a move about to hit, whose first target is `target`:
/// the move's own check, then, if it passed, everyone else's handlers. It says whether the move goes ahead; if not, it
/// has failed, with `-fail` and `[still]`.
///
/// # Errors
///
/// If a handler returns one.
pub(crate) fn run(
    battle: &mut Battle<'_>,
    usable: &mut Usable,
    user: PokemonId,
    target: Option<PokemonId>,
    spread: bool,
    occurrence: u8,
) -> Result<bool, StepError> {
    if let Some(own) = moves::prepare_hit(usable.id) {
        let ready = battle.run_single_event(
            Effect::Move(usable.id),
            Bearer::Pokemon(user),
            Handler::PrepareHit,
            |battle| own(battle, user, usable, target, occurrence),
        )?;
        if !ready {
            battle.add_fail(user);
            battle.attr_last_move(Tag::Still, None)?;
            return Ok(false);
        }
    }
    run_others(battle, usable, user, spread)?;
    Ok(true)
}

/// Runs everyone else's handlers in the `PrepareHit` event, without the move's own
/// check, as Showdown's `runEvent` alone: also asked as a two-turn move charges
/// (`two_turn.rs`), with `spread` false.
///
/// # Errors
///
/// If a handler returns one.
pub(crate) fn run_others(
    battle: &mut Battle<'_>,
    usable: &mut Usable,
    user: PokemonId,
    spread: bool,
) -> Result<(), StepError> {
    let hook = |hooks: &Hooks| hooks.prepare_hit.map(|hook| (hook.priority, hook.run));
    let mut found = event_runner::on_pokemon(battle, user, Handler::PrepareHit, hook);
    found.extend(event_runner::on_side(
        &battle.state,
        user.side,
        Handler::PrepareHit,
        hook,
    ));
    found.extend(event_runner::on_field(
        &battle.state,
        Handler::PrepareHit,
        hook,
    ));
    battle.run_untied_event(found, |battle, handler| {
        (handler.hook)(battle, handler.holder, user, usable, spread)?;
        Ok(ControlFlow::Continue(()))
    })
}
