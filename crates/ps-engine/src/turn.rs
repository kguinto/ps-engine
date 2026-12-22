//! Playing a turn: Showdown's `commitChoices` and `turnLoop`, for turns in which every
//! Pokémon on the field uses a move.
//!
//! Moves go in order of priority, then of Speed. Showdown sorts the moves still to come
//! before each one, after recording everyone's Speed again, so a Pokémon whose Speed
//! changed partway through the turn moves at its new Speed. Pokémon with the same
//! priority and Speed are tied, and the tie is settled again at each sort, by the roll
//! for that moment: `t3:start:move-order` before the first move, and
//! `t3:after-p1a:move-order` after the move of whoever is in `p1a`.
//!
//! After the turn's first event, and after each move, Showdown checks for effects that
//! are waiting to act (`Update`). Nothing the engine has acts then, but each check is
//! still a moment, counted so that later rolls are named as the harness names them. The
//! sorting of moves when choices are made is settled again before the first move, so it
//! isn't a moment.

use crate::battle::Battle;
use crate::use_move::{self, MoveAction};
use crate::{
    Choices, LineKind, Moment, PokemonId, Position, Question, StepError, end_of_turn, moves,
    next_turn, speed, turn_choice,
};

/// Plays a turn, and asks for the next one's moves.
pub(crate) fn play(battle: &mut Battle<'_>, choices: &Choices) -> Result<(), StepError> {
    let mut actions = turn_choice::read(battle, choices)?;
    // Some moves add actions of their own before the turn's moves, which changes when
    // things happen, so every move has to be one the engine can use before any is.
    for action in &actions {
        moves::usable(battle, action.id)?;
    }
    battle.pending = actions.iter().map(|action| action.user).collect();
    battle.moment = Moment::Start;
    battle.add(LineKind::Spacer, Vec::new());
    // The turn's first event, then the check for waiting effects after it.
    battle.count_moment(Question::EffectOrder);

    while !actions.is_empty() {
        battle.update_speed();
        let order = order(battle, &actions)?;
        let next = actions
            .iter()
            .position(|action| battle.state.position(action.user) == Some(order[0]))
            .expect("the first in the order has an action");
        let action = actions.remove(next);
        battle.pending.retain(|id| *id != action.user);
        if let Some(position) = battle.state.position(action.user) {
            battle.moment = Moment::After(position);
        }
        use_move::run(battle, action)?;
        battle.count_moment(Question::EffectOrder);
    }

    end_of_turn::run(battle)?;
    next_turn::begin(battle)
}

/// The moves still to come in the order they'll be used, as Showdown sorts its queue.
fn order(battle: &mut Battle<'_>, actions: &[MoveAction]) -> Result<Vec<Position>, StepError> {
    let name = battle.count_moment(Question::MoveOrder);
    let keyed = actions
        .iter()
        .map(|action| {
            let position = position(battle, action.user);
            let priority = battle.patch.moves[action.id.as_str()].priority;
            let speed = speed::action_speed(battle.state.pokemon(action.user));
            ((-priority, -speed), position)
        })
        .collect();
    battle.speed_sort(keyed, name)
}

fn position(battle: &Battle<'_>, id: PokemonId) -> Position {
    battle
        .state
        .position(id)
        .expect("everyone with a move to come is on the field")
}
