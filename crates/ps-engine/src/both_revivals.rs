//! Both sides asked whom to revive with Revival Blessing in one request: a player who
//! passed on it earlier in the turn is asked again after the foe's own Revival Blessing,
//! as `switch_request.rs` asks every Pokémon still marked.
//!
//! Each player answers as when asked alone (`revival_choice.rs`). Showdown's
//! `commitChoices` sorts the `revivalblessing` actions chosen by their users' Speed, so
//! the faster revives first, and a tie is settled by
//! `t<turn>:after-p2a:revival-order`, named after the foe whose move made the request.
//! After each revival Showdown resolves faints, checks for a win and for waiting effects
//! (`Update`), and then for a switch request: a player who passed is still marked, and
//! is asked again alone, as after any action. A Pokémon revived where it fainted
//! switches back in once the revivals are over, before the moves left, or after the end
//! of the turn (`revival.rs`).
//!
//! Not supported, each an `Unported` error:
//! - both players passing, which leaves two users marked, while `Battle::revival_passed`
//!   holds one;
//! - both reviving a Pokémon that fainted in its slot this turn, which leaves two waiting
//!   to switch back in, while `Battle::inactive_in_slot` holds one;
//! - one reviving a Pokémon where it fainted while the other passes, so that the player
//!   who passed is asked again while that Pokémon waits to switch back in.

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

/// Whether the turn waits for both sides to choose whom to revive: the foe's Revival
/// Blessing made the request (`RestOfTurn::cause`), and a player who passed is asked
/// again in it (`RestOfTurn::reviving`).
pub(crate) fn waiting(battle: &Battle<'_>) -> bool {
    battle.state.rest_of_turn.as_ref().is_some_and(|rest| {
        rest.reviving.is_some() && rest.cause == SwitchCause::Move(revival_blessing())
    })
}

/// Reads both players' revivals, plays them in order, then asks again a player who
/// passed, or plays the rest of the turn.
pub(crate) fn play(battle: &mut Battle<'_>, choices: &Choices) -> Result<(), StepError> {
    let rest = battle
        .state
        .rest_of_turn
        .clone()
        .expect("the turn is waiting for both revivals");
    let users = [
        rest.reviving.expect("a player who passed is asked again"),
        rest.after,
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
    if revived.is_empty() {
        return Err(StepError::Unported(Cow::Borrowed(
            "both players passing on Revival Blessing at once",
        )));
    }
    if in_slot.len() > 1 {
        return Err(StepError::Unported(Cow::Borrowed(
            "two Pokémon revived with Revival Blessing at once where they fainted",
        )));
    }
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
    battle.revival_passed = None;
    let returning = in_slot.first().copied();
    for &(at, id) in &revived {
        revival::revive(battle, at, id);
        // A Pokémon revived where it fainted is in its slot but not active until it
        // switches back in.
        battle.inactive_in_slot = returning;
        let ended = battle.after_action();
        battle.inactive_in_slot = None;
        if ended? {
            return Ok(());
        }
    }
    if let Some(at) = passed {
        let (last, _) = *revived.last().expect("someone revived");
        battle.revival_passed = battle.state.at(at);
        if switch_request::ask(battle, None, Ending::Move(last), Some(rest.queue.clone()))? {
            return Ok(());
        }
    }
    match returning {
        Some(id) => revival::come_back_then_play(battle, rest.queue, id),
        None => turn::play_moves(battle, rest.queue.moves, true),
    }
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
