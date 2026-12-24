//! The checks that can stop a move as its user goes to use it: Showdown's `BeforeMove`
//! event for the user's conditions, then, once the log says the move was used, the
//! move's own `onTry` and `PrepareHit` (`use_move.rs` runs them in that order).
//!
//! In `BeforeMove`, by Showdown's priorities: sleep (`conditions/sleep.rs`, 10), a
//! flinch (8), Disable (`moves/disable.rs`, 7), Throat Chop (`moves/throatchop.rs`, 6),
//! Gravity (`moves/gravity.rs`, 6, after Throat Chop as a field condition sorts with a
//! Speed of 0), Taunt (`moves/taunt.rs`, 5), a foe's Imprison (`moves/imprison.rs`, 4),
//! confusion (`conditions/confusion.rs`, 3), then paralysis (`paralysis.rs`, 1). The
//! first that stops the move ends the event, as
//! Showdown's `runEvent` stops at the first `false`. A move stopped there takes no PP.

use crate::battle::Battle;
use crate::conditions::{Flinch, confusion, sleep};
use crate::moves::{self, Usable};
use crate::paralysis;
use crate::status_guards::Refusal;
use crate::trace::Bearer;
use crate::{Arg, Effect, Handler, LineKind, MoveId, PokemonId, Position, StepError, Tag};

/// Whether something stops a Pokémon's move before it's used, saying so: Showdown's
/// `BeforeMove` for the user's conditions and a foe's Imprison.
///
/// # Errors
///
/// If a roll can't be made.
pub(crate) fn stopped_before(
    battle: &mut Battle<'_>,
    user: PokemonId,
    position: Position,
    id: MoveId,
) -> Result<bool, StepError> {
    Ok(sleep::stops_move(battle, user)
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
            battle.add(LineKind::Fail, vec![Arg::Pokemon(battle.pokemon_ref(user))]);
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
    let args = vec![
        Arg::Pokemon(battle.pokemon_ref(user)),
        Arg::Text("flinch".into()),
    ];
    battle.add(LineKind::Cant, args);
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
    battle.add(LineKind::Fail, vec![Arg::Pokemon(battle.pokemon_ref(user))]);
    battle.attr_last_move(Tag::Still, None)?;
    Ok(false)
}
