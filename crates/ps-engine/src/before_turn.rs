//! Moves that do something of their own before anything else in the turn, Counter and
//! Mirror Coat: Showdown's `beforeTurnCallback` and its `beforeTurnMove` action.
//!
//! When choices are made, Showdown gives each such move an action of its own, which goes
//! just after the turn's first event, before switches, Mega Evolutions and every move.
//! The actions go fastest first by Speed, with ties settled by `t3:start:before-turn-order`.
//! Each action only starts a condition on its user, which says nothing, but the order
//! still matters: the check for waiting effects after each is named after its user
//! (`t3:after-p1a:effect-order`), and the first sort of the moves after whoever went
//! last. Like Mega Evolutions, these actions aren't sorted again between them, since
//! Showdown only sorts the queue again before a move.
//!
//! Showdown calls the move's `beforeTurnCallback` straight from the move, not through an
//! event, so nothing is sorted with it. Each comes from the move's own hook table
//! ([`Hooks::before_turn`](crate::effects::Hooks); `moves::events`) and runs alone
//! ([`Battle::run_single_event`]) if its user is on the field and hasn't fainted, then the
//! battle checks for waiting effects (`Update`), as after any action, named after its
//! user's position (`t1:after-p1a:effect-order`).

use crate::battle::Battle;
use crate::moves;
use crate::speed::{Precedence, Ranked};
use crate::trace::Bearer;
use crate::use_move::{Chosen, MoveAction};
use crate::{Effect, Handler, Moment, MoveId, PokemonId, Position, Question, StepError, speed};

/// What a move does before anything else in the turn, once it's chosen, called with its
/// user and the move: Showdown's `beforeTurnCallback`.
pub(crate) type BeforeTurn = fn(&mut Battle<'_>, PokemonId, MoveId);

/// A move chosen with a hook that runs before the turn: its user, the move and the hook.
pub(crate) type BeforeTurnAction = (PokemonId, MoveId, BeforeTurn);

/// The moves chosen that have a hook, with their users, in the order their hooks run, as
/// Showdown sorts its queue when choices are made: fastest first, with ties settled by
/// the roll `t3:start:before-turn-order`.
///
/// # Errors
///
/// If working out a Speed needs something that isn't ported, or the tie's roll is set
/// to something that isn't an order of the Pokémon tied.
pub(crate) fn order(
    battle: &mut Battle<'_>,
    actions: &[MoveAction],
) -> Result<Vec<BeforeTurnAction>, StepError> {
    let chosen: Vec<BeforeTurnAction> = actions
        .iter()
        .filter_map(|action| {
            let Chosen::Move(id) = action.id else {
                return None;
            };
            Some((action.user, id, moves::events(id).before_turn?))
        })
        .collect();
    if chosen.is_empty() {
        return Ok(chosen);
    }
    let name = battle.count_moment(Question::BeforeTurnOrder);
    let keyed = chosen
        .iter()
        .map(|&(user, id, _)| {
            let speed = speed::action_speed(battle, user)?;
            Ok(Ranked::new(Precedence::speed(speed), position(battle, user)).of(Effect::Move(id)))
        })
        .collect::<Result<_, StepError>>()?;
    let order = battle.speed_sort(keyed, name)?;
    Ok(order
        .into_iter()
        .map(|place| {
            *chosen
                .iter()
                .find(|(user, _, _)| battle.state.position(*user) == Some(place))
                .expect("each in the order has a hook")
        })
        .collect())
}

/// Runs the hooks in the order given ([`order`]), each followed by a check for waiting
/// effects.
///
/// # Errors
///
/// If a waiting effect needs something that isn't ported.
pub(crate) fn run(battle: &mut Battle<'_>, order: &[BeforeTurnAction]) -> Result<(), StepError> {
    for &(user, id, hook) in order {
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

fn position(battle: &Battle<'_>, id: PokemonId) -> Position {
    battle
        .state
        .position(id)
        .expect("everyone with a move to come is on the field")
}
