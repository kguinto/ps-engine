//! Moves that do something of their own before anything else in the turn, Counter and
//! Mirror Coat: Showdown's `beforeTurnCallback` and its `beforeTurnMove` action.
//!
//! When choices are made, Showdown gives each such move an action of its own, which goes
//! just after the turn's first event, before switches, Mega Evolutions and every move.
//! The actions go fastest first by Speed. Two at the same Speed are tied, but the order
//! can't change anything: each only starts a condition on its user, which says nothing,
//! and the check for waiting effects after each finds nothing new to act, since the one
//! after the turn's first event has just run. So the engine doesn't roll for it, and the
//! harness has no name for it.
//!
//! Showdown calls the move's `beforeTurnCallback` straight from the move, not through an
//! event, so nothing is sorted with it. Each comes from the move's own hook table
//! ([`Hooks::before_turn`](crate::effects::Hooks); `moves::events`) and runs alone
//! ([`Battle::run_single_event`]) if its user is on the field and hasn't fainted, then the
//! battle checks for waiting effects (`Update`), as after any action, named after its
//! user's position (`t1:after-p1a:effect-order`).

use crate::battle::Battle;
use crate::moves;
use crate::trace::Bearer;
use crate::use_move::{Chosen, MoveAction};
use crate::{Effect, Handler, Moment, MoveId, PokemonId, StepError, speed};

/// What a move does before anything else in the turn, once it's chosen, called with its
/// user and the move: Showdown's `beforeTurnCallback`.
pub(crate) type BeforeTurn = fn(&mut Battle<'_>, PokemonId, MoveId);

/// Runs the hooks of the moves chosen that have one, fastest first, each followed by a
/// check for waiting effects.
///
/// # Errors
///
/// If a waiting effect needs something that isn't ported.
pub(crate) fn run(battle: &mut Battle<'_>, actions: &[MoveAction]) -> Result<(), StepError> {
    let mut chosen = Vec::new();
    for action in actions {
        if let Chosen::Move(id) = action.id
            && let Some(hook) = moves::events(id).before_turn
        {
            let speed = speed::action_speed(battle, action.user)?;
            chosen.push((speed, action.user, id, hook));
        }
    }
    // Stable, so a tie keeps the order the moves were chosen in.
    chosen.sort_by_key(|&(speed, _, _, _)| -speed);
    for (_, user, id, hook) in chosen {
        run_one(battle, user, id, hook)?;
    }
    Ok(())
}

/// Runs one move's hook for its user, if the user is on the field and hasn't fainted,
/// then checks for waiting effects, as Showdown's `beforeTurnMove` action does. Encore
/// can give a Pokémon such an action partway through the turn (`moves/encore.rs`).
///
/// # Errors
///
/// If a waiting effect needs something that isn't ported.
pub(crate) fn run_one(
    battle: &mut Battle<'_>,
    user: PokemonId,
    id: MoveId,
    hook: BeforeTurn,
) -> Result<(), StepError> {
    let Some(at) = battle.state.position(user) else {
        return Ok(());
    };
    if battle.fainted(user) {
        return Ok(());
    }
    battle.moment = Moment::After(at);
    battle.run_single_event(
        Effect::Move(id),
        Bearer::Pokemon(user),
        Handler::BeforeTurnCallback,
        |battle| {
            hook(battle, user, id);
            Ok(())
        },
    )?;
    battle.check_waiting()
}
