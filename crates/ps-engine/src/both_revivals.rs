//! Both sides asked whom to revive with Revival Blessing in one request: a player who
//! passed on it earlier in the turn is asked again after the foe's own Revival Blessing,
//! as `switch_request.rs` asks every Pokémon still marked.
//!
//! Each player answers as when asked alone (`revival_choice.rs`). Showdown's
//! `commitChoices` sorts the `revivalblessing` actions chosen by their users' Speed, so
//! the faster revives first, and a tie is settled by `t<turn>:after-p2a:revival-order`,
//! named after the Pokémon whose action made the request, here the foe whose move it
//! was. After each revival Showdown resolves faints, checks for a win and for waiting
//! effects (`Update`), and then for a switch request: a player who passed is still
//! marked, and is asked again alone, as after any action. A Pokémon revived where it
//! fainted switches back in once the revivals are over, before the moves left, or after
//! the end of the turn (`revival.rs`). If both revive one there, Showdown queues their
//! switches in the order of the revivals. Before a move left, which can only be one of
//! theirs, since they fainted before moving, it sorts them ahead of it by the revived
//! Pokémon's Speed, with a tie settled by `t<turn>:after-p2a:switch-order`; with no move
//! left, they come after the end of the turn, in the order of the revivals.
//!
//! If both pass, no action runs, and both users stay marked (`Battle::revival_passed`),
//! so both are asked again in one request after the next action, while their slots keep
//! the mark (`RestOfTurn::reviving_too`), and answer it the same way.
//!
//! Not supported, an `Unported` error: one reviving a Pokémon where it fainted while the
//! other passes, so that the player who passed is asked again while that Pokémon waits
//! to switch back in, as described at the error.

use std::borrow::Cow;

use crate::battle::Battle;
use crate::self_switch::revival_blessing;
use crate::speed::{self, Precedence, Ranked};
use crate::state::SwitchCause;
use crate::switch_request::{self, Ending};
use crate::{
    Choices, LineKind, Moment, PokemonId, Position, Question, StepError, revival, revival_choice,
    turn,
};

/// Whether the turn waits for both sides to choose whom to revive: a player who passed
/// is asked again (`RestOfTurn::reviving`), and either the foe's Revival Blessing made
/// the request (`RestOfTurn::cause`), or the foe passed too
/// (`RestOfTurn::reviving_too`).
pub(crate) fn waiting(battle: &Battle<'_>) -> bool {
    battle.state.rest_of_turn.as_ref().is_some_and(|rest| {
        rest.reviving.is_some()
            && (rest.reviving_too.is_some() || rest.cause == SwitchCause::Move(revival_blessing()))
    })
}

/// Reads both players' revivals, plays them in order, then asks again a player who
/// passed, or plays the rest of the turn. If both pass, the rest of the turn goes on,
/// with both asked again after the next action.
pub(crate) fn play(battle: &mut Battle<'_>, choices: &Choices) -> Result<(), StepError> {
    let rest = battle
        .state
        .rest_of_turn
        .clone()
        .expect("the turn is waiting for both revivals");
    let users = [
        rest.reviving.expect("a player who passed is asked again"),
        rest.reviving_too.unwrap_or(rest.after),
    ];
    let mut chosen = Vec::new();
    for at in users {
        chosen.push((at, revival_choice::read(battle, at, choices.side(at.side))?));
    }
    let revived: Vec<(Position, PokemonId)> = chosen
        .iter()
        .filter_map(|&(at, revived)| revived.map(|revived| (at, revived)))
        .collect();
    let passed = chosen
        .iter()
        .find(|(_, revived)| revived.is_none())
        .map(|&(at, _)| at);
    let in_slot: Vec<PokemonId> = revived
        .iter()
        .map(|&(_, id)| id)
        .filter(|&id| battle.state.position(id).is_some())
        .collect();
    // Not ported. Showdown's `runAction` checks for a switch request before it sorts its
    // queue, so the player who passed is asked again with the revived Pokémon's
    // `instaswitch` still at the end of the queue. Its pass runs no action and sorts
    // nothing, so the next move in the queue runs first, with the revived Pokémon in its
    // slot but not active, and only then is the switch sorted ahead of the moves left.
    // With no move left, it comes after the end of the turn. A port needs that wait kept
    // in the saved state across the request (`BattleState::off_field_in_slot` holds it
    // only for a switch request), and the revived Pokémon kept inactive through a move.
    if passed.is_some() && !in_slot.is_empty() {
        return Err(StepError::Unported(Cow::Borrowed(
            "a revival passed on again while a Pokémon revived with Revival Blessing waits to switch back in",
        )));
    }
    battle.state.rest_of_turn = None;
    battle.update_speed()?;
    battle.moment = Moment::After(rest.after);
    let revived = order(battle, revived)?;
    battle.add(LineKind::Spacer, Vec::new());
    if revived.is_empty() {
        // Showdown's `pass` is no action, so both users keep their `switchFlag`, and
        // nothing sorts the queue before the next action (`revival.rs`).
        battle.revival_passed = users.iter().filter_map(|&at| battle.state.at(at)).collect();
        return turn::play_moves(battle, rest.queue.moves, false);
    }
    battle.revival_passed.clear();
    // Those revived where they fainted, in the order of their revivals, as Showdown
    // queues their switches back in.
    let returning: Vec<PokemonId> = revived
        .iter()
        .map(|&(_, id)| id)
        .filter(|id| in_slot.contains(id))
        .collect();
    for &(at, id) in &revived {
        revival::revive(battle, at, id);
        // A Pokémon revived where it fainted is in its slot but not active until it
        // switches back in.
        battle.inactive_in_slot.clone_from(&returning);
        let ended = battle.after_action();
        battle.inactive_in_slot.clear();
        if ended? {
            return Ok(());
        }
    }
    if let Some(at) = passed {
        let (last, _) = *revived.last().expect("someone revived");
        battle.revival_passed = battle.state.at(at).into_iter().collect();
        if switch_request::ask(battle, None, Ending::Move(last), Some(rest.queue.clone()))? {
            return Ok(());
        }
    }
    if returning.is_empty() {
        return turn::play_moves(battle, rest.queue.moves, true);
    }
    revival::come_back_then_play(battle, rest.queue, &returning)
}

/// The revivals in the order Showdown's queue sorts them: by their users' Speed, with a
/// tie settled by the `revival-order` roll.
fn order(
    battle: &mut Battle<'_>,
    revived: Vec<(Position, PokemonId)>,
) -> Result<Vec<(Position, PokemonId)>, StepError> {
    if revived.len() < 2 {
        return Ok(revived);
    }
    let name = battle.count_moment(Question::RevivalOrder);
    let mut keyed = Vec::new();
    for &(at, _) in &revived {
        let user = battle
            .state
            .at(at)
            .expect("Revival Blessing's user is on the field");
        let speed = speed::action_speed(battle, user)?;
        keyed.push(Ranked::new(Precedence::speed(speed), at));
    }
    let order = battle.speed_sort(keyed, name)?;
    Ok(order
        .into_iter()
        .map(|at| {
            *revived
                .iter()
                .find(|&&(user, _)| user == at)
                .expect("each in the order revives")
        })
        .collect())
}
