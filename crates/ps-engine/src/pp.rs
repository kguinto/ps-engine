//! What using a move costs in PP: one as it's used, and more for each foe's Pressure
//! once its `move` line is written (`use_move.rs`). Struggle costs none, nor does the
//! strike of a two-turn move, which Showdown uses as a locked move (`two_turn.rs`).
//!
//! The extra PP is Showdown's `DeductPP` event, asked of each Pokémon the move is aimed
//! at, through the event runner (`event_runner.rs`): each effect of that Pokémon's that
//! answers ([`Hooks::deduct_pp`]) adds what it gives, as Pressure gives one against a
//! foe's move (`effects/abilities/pressure.rs`). No two ported handlers of one Pokémon can
//! tie, and the harness names no roll for the event either.
//!
//! Struggle is checked for by its id. It isn't one of its user's moves, so it has no PP
//! to take: Showdown's `Pokemon.deductPP` finds no move slot for it and takes none, and
//! `runMove` checks its id so that taking none doesn't make it fail as out of PP.

use std::ops::ControlFlow;

use ps_data::MoveFlag;

use crate::battle::Battle;
use crate::effects::Hooks;
use crate::event_runner;
use crate::moves::{self, Usable};
use crate::{Arg, Effect, Handler, LineKind, MoveId, MoveTarget, PokemonId, StepError};

/// How many more PP an effect makes a move aimed at its holder take, and its priority:
/// higher goes first.
#[derive(Clone, Copy)]
pub(crate) struct DeductPp {
    /// Showdown's `onDeductPPPriority`.
    pub priority: i8,
    /// Called with the effect's holder and the move's user: how many more PP, if any.
    pub run: fn(&Battle<'_>, PokemonId, PokemonId) -> Option<u8>,
}

/// Takes more PP for each Pokémon the move is aimed at whose effects count against it,
/// as Showdown's `DeductPP` event: a foe's Pressure, not an ally's. A move aimed at the whole
/// field counts its user's foes; one aimed at either side, none. Some moves, such as
/// those that strike later, name every foe in their data instead. A move with no target
/// left counts nobody.
///
/// # Errors
///
/// If two handlers tie, which no ported ones can.
pub(crate) fn pressure(
    battle: &mut Battle<'_>,
    usable: &Usable,
    user: PokemonId,
    targets: &[PokemonId],
) -> Result<(), StepError> {
    // Struggle has no PP to take. Showdown's `useMoveInner` runs the event for it too,
    // with no check for Struggle, but `Pokemon.deductPP` then finds no move slot for it
    // and takes none. The engine skips the event, so Pressure's handler, which changes
    // nothing else, isn't traced for Struggle as Showdown runs it.
    // A move Magic Bounce sent back comes from an ability, which has no PP for Pressure
    // to take: Showdown runs the event only for a move with no source, or one from a move.
    if targets.is_empty() || moves::struggle::is(usable.id) || usable.bounced.is_some() {
        return Ok(());
    }
    // Champions leaves out a foe inside its partner's mouth through Commander here, but
    // not for a move aimed at the whole field.
    let pressured: Vec<PokemonId> = if usable.data.flags.contains(&MoveFlag::Mustpressure) {
        crate::targets::reachable_foes(battle, user)
    } else {
        match usable.data.target {
            MoveTarget::All => battle.foes(user),
            MoveTarget::AllySide | MoveTarget::FoeSide => Vec::new(),
            _ => targets.to_vec(),
        }
    };
    let mut extra = 0u8;
    for holder in pressured {
        let hook = |hooks: &Hooks| hooks.deduct_pp.map(|hook| (hook.priority, hook.run));
        let found = event_runner::on_pokemon(battle, holder, Handler::DeductPp, hook);
        battle.run_untied_event(found, |battle, handler| {
            if let Some(more) = (handler.hook)(battle, holder, user) {
                extra = extra.saturating_add(more);
            }
            Ok(ControlFlow::Continue(()))
        })?;
    }
    if extra == 0 {
        return Ok(());
    }
    // The move this one was used from inside, as Sleep Talk, pays instead: Showdown's
    // `callerMoveForPressure`.
    let id = usable.source.unwrap_or(usable.id);
    let pp = battle
        .state
        .pokemon(user)
        .moves()
        .iter()
        .find(|slot| slot.id == id)
        .expect("a chosen move is one of its user's")
        .pp;
    battle.set_pp(user, id, pp.saturating_sub(extra));
    Ok(())
}

/// Takes a PP for the move, or says it can't be used if there's none left. The move
/// counts as used either way. Struggle isn't one of its user's moves, and takes none.
pub(crate) fn take(battle: &mut Battle<'_>, user: PokemonId, id: MoveId) -> bool {
    if moves::struggle::is(id) {
        return true;
    }
    battle.write_move_used(user, id, true);
    let pp = battle
        .state
        .pokemon(user)
        .moves()
        .iter()
        .find(|slot| slot.id == id)
        .expect("a chosen move is one of its user's")
        .pp;
    if pp == 0 {
        let args = vec![
            battle.pokemon_arg(user),
            Arg::Text("nopp".into()),
            Arg::Effect(Effect::Move(id)),
        ];
        battle.add(LineKind::Cant, args);
        return false;
    }
    battle.set_pp(user, id, pp - 1);
    true
}
