//! The switch back in of a Pokémon revived with Revival Blessing where it fainted, which
//! Showdown's `revivalblessing` action queues (`instaswitch`, order 3) at the end of its
//! queue with `addChoice` (`revival.rs`).
//!
//! Showdown sorts its queue before the next move (gen 8 and later, `runAction` in
//! `sim/battle.ts`), which puts the switch ahead of the moves left, and no sort comes
//! with no move left, so it comes after the end of the turn then. Two revived at once
//! are sorted by Speed (`both_revivals.rs`).
//!
//! A move moved up has order 3 too (`prioritizeAction` in `sim/battle-queue.ts`), as a
//! Round moved up by the action that made the switch request the revival was chosen in,
//! so the switch and the move go by priority, 0 for the switch, then by Speed, with a
//! tie shuffled. The harness names that shuffle as any tie between actions of order 3,
//! `t<turn>:after-p1a:switch-order`, as an order of the positions of the move's user and
//! of the revived Pokémon. Everything else in the queue comes after both. A move that
//! goes first is used with the revived Pokémon in its slot but not active
//! (`Battle::inactive_in_slot`), and the switch is next after it, with no sort between,
//! unless the move moved another up, which goes through the same sort. Once back in, its
//! effects on coming in (`runSwitch`, order 101) wait behind any move moved up, with
//! those of the Pokémon that came in before the revival, and run together with them once
//! it's gone (`waiting_switch_in.rs`). Its own move, if it fainted before using it, is
//! canceled as it switches in, as Showdown's `switchIn` cancels the actions of the
//! Pokémon leaving its slot. [`before_next`] runs before each action of `turn.rs`'s
//! loop, so that a Pokémon sorted once stays ahead of the moves that aren't moved up. A
//! battle won while it waits there ends with it in its slot but off the field
//! (`BattleState::off_field_in_slot`), as Showdown leaves it. The engine refuses with
//! `Unported` a switch request while it waits behind the move.

use std::borrow::Cow;

use crate::battle::Battle;
use crate::send_out;
use crate::speed::{self, Precedence, Ranked};
use crate::state::{Progress, TurnQueue};
use crate::use_move::{Chosen, MoveAction};
use crate::{
    Moment, PokemonId, Position, Question, StepError, drag, end_of_turn, move_priority, next_turn,
    switch_in, turn, waiting_switch_in,
};

/// Switches the Pokémon revived where they fainted back in, given in the order of their
/// revivals, then plays the moves left in `queue`: before them, or after the end of the
/// turn if none are left, as Showdown's `instaswitch` for each comes at the end of its
/// queue.
pub(crate) fn come_back_then_play(
    battle: &mut Battle<'_>,
    queue: TurnQueue,
    returning: &[PokemonId],
) -> Result<(), StepError> {
    if queue.moves.is_empty() {
        return come_back_after_turn(battle, returning);
    }
    come_back(battle, &queue, returning)?;
    if battle.state.ended() {
        return Ok(());
    }
    // Showdown's `switchIn` cancels the actions of a Pokémon switching out, which here is
    // the revived Pokémon itself, still in its slot: the move it had left when it fainted.
    let mut moves = queue.moves;
    moves.retain(|(action, _)| !returning.contains(&action.user));
    turn::play_moves(battle, moves, true)
}

/// Switches the Pokémon revived where they fainted back in, as Showdown's queued
/// `instaswitch` for each, with moves still to come. The queue is sorted first, as before
/// any move: the switches go ahead of the moves, by the revived Pokémon's Speed, with a
/// tie settled by the `switch-order` roll, named after the last revival's user. The
/// moves left can only be those of the revived Pokémon, which fainted before moving, and
/// each is canceled as it switches in.
///
/// The revived Pokémon are in their slots but not active while Showdown sorts, so their
/// Speed is their stat with the field's handlers only (`speed.rs`): neither their own
/// effects, such as a Choice Scarf, nor their side's, such as Tailwind, count. They are
/// in [`Battle::inactive_in_slot`] for the sort, and the Speed recorded for them then
/// stays until each switches in, as Showdown's `pokemon.speed` does.
fn come_back(
    battle: &mut Battle<'_>,
    queue: &TurnQueue,
    returning: &[PokemonId],
) -> Result<(), StepError> {
    let before = std::mem::replace(&mut battle.inactive_in_slot, returning.to_vec());
    let sorted = sort_switches(battle, queue, returning);
    battle.inactive_in_slot = before;
    switch_back(battle, &sorted?)
}

/// The sort of [`come_back`], giving the order in which the revived Pokémon switch back
/// in.
fn sort_switches(
    battle: &mut Battle<'_>,
    queue: &TurnQueue,
    returning: &[PokemonId],
) -> Result<Vec<PokemonId>, StepError> {
    battle.update_speed()?;
    // Counted even for one revival, which has no tie: the harness counts each question
    // whose actions are in the queue every time Showdown sorts it, tie or not
    // (`parity/harness/src/queue-ties.ts`), and the switch back in is in the queue here,
    // so a later `switch-order` at this moment is numbered as the harness numbers it.
    let name = battle.count_moment(Question::SwitchOrder);
    turn::order(battle, &queue.moves)?;
    if returning.len() < 2 {
        return Ok(returning.to_vec());
    }
    let mut keyed = Vec::new();
    for &id in returning {
        let speed = speed::action_speed(battle, id)?;
        let position = battle
            .state
            .position(id)
            .expect("a Pokémon revived where it fainted is in its slot");
        keyed.push(Ranked::new(Precedence::speed(speed), position));
    }
    Ok(battle
        .speed_sort(keyed, name)?
        .into_iter()
        .filter_map(|position| battle.state.at(position))
        .collect())
}

/// Plays the end of the turn, then switches the Pokémon revived where they fainted back
/// in, in the order of their revivals, when no move is left in the turn. Showdown's
/// `addChoice` puts each `instaswitch` at the end of its queue, after the turn's
/// `residual` action, and nothing sorts the queue, which Showdown does only before a
/// move. The end of the turn runs with them still in their slots, but not active
/// (`Battle::inactive_in_slot`), and so does the drag of a Pokémon a Red Card hit by
/// Future Sight forced out then (`drag.rs`), which Showdown makes after its `residual`
/// action as after any other. A revived Pokémon dragged out there doesn't switch back
/// in, as Showdown's `switchIn` cancels its `instaswitch` as it leaves; none can be now,
/// as a Red Card ignores an attacker that isn't active, but the others would still
/// switch back in. Showdown resolves faints after that, with a check for a
/// win, as after any end of the turn, so a Pokémon that Perish Song's end knocks out
/// faints before the switch, and a win ends the battle before it. A battle won there
/// ends with the revived Pokémon in its slot but off the field
/// (`BattleState::off_field_in_slot`). Since an `instaswitch` comes next, Showdown
/// checks for neither waiting effects nor Emergency Exit after the end of the turn.
///
/// # Errors
///
/// `Unported` for a battle won there with two waiting, which the state can't hold, and
/// which can't happen; and for every one waiting dragged out, after which Showdown,
/// with no `instaswitch` next, would check for waiting effects and Emergency Exit as
/// after any end of the turn.
pub(crate) fn come_back_after_turn(
    battle: &mut Battle<'_>,
    returning: &[PokemonId],
) -> Result<(), StepError> {
    battle.inactive_in_slot = returning.to_vec();
    // A Red Card hit by Future Sight forces its attacker out, which Showdown drags out
    // after the `residual` action, before the switches back in, as in `turn.rs`.
    let ended = end_of_turn::run(battle).and_then(|()| drag::run(battle));
    // Those still waiting, in the order of their revivals: one dragged out has left the
    // list (`drag.rs`).
    let returning = std::mem::take(&mut battle.inactive_in_slot);
    ended?;
    // The end of the turn takes the mark off the slot of a Pokémon whose player passed,
    // as in `turn.rs`.
    battle.revival_passed.clear();
    if !battle.state.ended() {
        battle.resolve_faints(true, true)?;
    }
    if battle.state.ended() {
        match returning[..] {
            [] => return Ok(()),
            [revived] => {
                battle.write_off_field_in_slot(revived);
                return Ok(());
            }
            _ => {}
        }
        // Can't happen: two wait only when both sides revived one, and a revived Pokémon
        // keeps its HP until it's back in, since Showdown's damage refuses a Pokémon that
        // isn't active, and fainting cleared the volatiles, such as Perish Song, that
        // could knock it out directly. So each side still has a Pokémon left, and nobody
        // wins at that end of the turn.
        return Err(StepError::Unported(Cow::Borrowed(
            "a battle won at the end of the turn while two Pokémon revived with Revival Blessing wait to switch back in",
        )));
    }
    if returning.is_empty() {
        return Err(StepError::Unported(Cow::Borrowed(
            "the drag at the end of the turn of every Pokémon revived with Revival Blessing waiting in its slot to switch back in",
        )));
    }
    switch_back(battle, &returning)?;
    if battle.state.ended() {
        return Ok(());
    }
    if let Some(slots) = battle.mark_for_replacement() {
        battle.state.progress = Progress::Switch(slots);
        return Ok(());
    }
    next_turn::begin(battle)
}

/// The switches of the Pokémon revived where they fainted, each back in to its own
/// place, in the order given, like any chosen one, Pursuit's chance included. Showdown
/// checks for waiting effects (`Update`) only after the last, since an `instaswitch`
/// follows each of the others, then runs the effects of all of them on coming in
/// together, as one `runSwitch`.
fn switch_back(battle: &mut Battle<'_>, returning: &[PokemonId]) -> Result<(), StepError> {
    if switch_back_in(battle, returning, &[])? {
        return Ok(());
    }
    switch_in::run(battle, returning)?;
    battle.resolve_faints(true, true)?;
    Ok(())
}

/// The switches of [`switch_back`], without the effects on coming in, with those in
/// `still_waiting` kept in their slots, not active, throughout. Says whether the battle
/// ended.
pub(crate) fn switch_back_in(
    battle: &mut Battle<'_>,
    returning: &[PokemonId],
    still_waiting: &[PokemonId],
) -> Result<bool, StepError> {
    for (i, &revived) in returning.iter().enumerate() {
        let position = battle
            .state
            .position(revived)
            .expect("a Pokémon revived where it fainted is in its slot");
        battle.moment = Moment::After(position);
        // Pursuit's chance, then the check for waiting effects after it.
        battle.check_waiting()?;
        battle.leave_field(revived);
        // The others are still in their slots, not active, until their own switches.
        battle.inactive_in_slot = returning[i + 1..].to_vec();
        battle.inactive_in_slot.extend_from_slice(still_waiting);
        let came = send_out::come_in(battle, revived, send_out::Entry::Switch);
        battle.inactive_in_slot = still_waiting.to_vec();
        came?;
        if i + 1 < returning.len() {
            battle.resolve_faints(true, true)?;
            if battle.state.ended() {
                return Ok(true);
            }
        } else if battle.after_action()? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Plays the moves left, `moves`, after a revival with a move moved up among them, with
/// `returning`, if any, the Pokémon revived where it fainted, waiting in its slot to
/// switch back in.
///
/// # Errors
///
/// `Unported` for a switch request while it waits, as the module doc says.
pub(crate) fn play_behind(
    battle: &mut Battle<'_>,
    moves: Vec<(MoveAction, i8)>,
    returning: Option<PokemonId>,
) -> Result<(), StepError> {
    battle.inactive_in_slot = returning.into_iter().collect();
    battle.inactive_sorted_ahead = false;
    let played = turn::play_moves(battle, moves, true);
    let waiting = std::mem::take(&mut battle.inactive_in_slot);
    battle.inactive_sorted_ahead = false;
    played?;
    match waiting[..] {
        [] => return Ok(()),
        // Showdown leaves it in its slot, off the field, as at the end of the turn.
        [revived] if battle.state.ended() => {
            battle.write_off_field_in_slot(revived);
            return Ok(());
        }
        _ => {}
    }
    Err(StepError::Unported(Cow::Borrowed(
        "the turn stopping while a Pokémon revived with Revival Blessing waits in its slot to switch back in behind a move moved up",
    )))
}

/// Before the next action of the turn, `actions` being the moves still to come, sorted
/// first if `sort` says so: switches back in the Pokémon revived where they fainted that
/// go before it, as the module doc says. Sorting them sorts `actions` too, and clears
/// `sort`; switching them back in sets it, since Showdown sorts its queue again after
/// the switch when a move comes next. Says whether the battle ended.
///
/// # Errors
///
/// `Unported` from the switches or the effects waiting (`waiting_switch_in.rs`).
pub(crate) fn before_next(
    battle: &mut Battle<'_>,
    actions: &mut Vec<(MoveAction, i8)>,
    sort: &mut bool,
) -> Result<bool, StepError> {
    if battle.inactive_in_slot.is_empty() || !(*sort || battle.inactive_sorted_ahead) {
        return Ok(false);
    }
    let moved_up = turn::moved_up_to_come(actions);
    let going = if battle.inactive_sorted_ahead && !moved_up {
        // Next since the last sort, which Showdown doesn't make before a switch.
        battle.inactive_in_slot.clone()
    } else if *sort {
        *sort = false;
        sort_ahead(battle, actions)?
    } else {
        // Sorted behind the move moved up, which goes first.
        return Ok(false);
    };
    if going.is_empty() {
        return Ok(false);
    }
    let still_waiting: Vec<PokemonId> = battle
        .inactive_in_slot
        .iter()
        .copied()
        .filter(|id| !going.contains(id))
        .collect();
    battle.inactive_in_slot.clone_from(&still_waiting);
    battle.inactive_sorted_ahead = !still_waiting.is_empty();
    let ended = switch_back_in(battle, &going, &still_waiting)?;
    actions.retain(|(action, _)| !going.contains(&action.user));
    battle.pending.retain(|id| !going.contains(id));
    if ended {
        return Ok(true);
    }
    if turn::moved_up_to_come(actions) {
        waiting_switch_in::keep(battle, &going)?;
    } else {
        battle.switch_ins_waiting.extend_from_slice(&going);
    }
    *sort = true;
    Ok(false)
}

/// Sorts the switches back in of the Pokémon waiting in their slots against the moves
/// moved up in `actions`, as Showdown sorts its queue before a move, and gives back those
/// that go before the first of those moves, in order, keeping the others in
/// [`Battle::inactive_in_slot`], in order, behind it. Then sorts `actions`, the rest of
/// the same sort.
fn sort_ahead(
    battle: &mut Battle<'_>,
    actions: &mut Vec<(MoveAction, i8)>,
) -> Result<Vec<PokemonId>, StepError> {
    battle.update_speed()?;
    let name = battle.count_moment(Question::SwitchOrder);
    let mut keyed = Vec::new();
    for id in battle.inactive_in_slot.clone() {
        let speed = speed::action_speed(battle, id)?;
        let precedence = Precedence::speed(speed).priority(0).fraction(0);
        keyed.push(Ranked::new(precedence, slot(battle, id)));
    }
    for &(action, fraction) in actions.iter() {
        if action.moved_up.is_none() || action.quashed {
            continue;
        }
        // Only a move can be moved up.
        let Chosen::Move(id) = action.id else {
            continue;
        };
        let priority = move_priority::modified(battle, action.user, id)?;
        let speed = speed::action_speed(battle, action.user)?;
        let precedence = Precedence::speed(speed)
            .priority(priority)
            .fraction(fraction);
        keyed.push(Ranked::new(precedence, slot(battle, action.user)));
    }
    let order: Vec<PokemonId> = battle
        .speed_sort(keyed, name)?
        .into_iter()
        .filter_map(|at| battle.state.at(at))
        .collect();
    let first_move = order
        .iter()
        .position(|id| !battle.inactive_in_slot.contains(id))
        .unwrap_or(order.len());
    let going = order[..first_move].to_vec();
    battle.inactive_in_slot = order[first_move..]
        .iter()
        .copied()
        .filter(|id| battle.inactive_in_slot.contains(id))
        .collect();
    battle.inactive_sorted_ahead = true;
    *actions = turn::order(battle, actions)?;
    Ok(going)
}

fn slot(battle: &Battle<'_>, id: PokemonId) -> Position {
    battle
        .state
        .position(id)
        .expect("a Pokémon waiting in its slot, or a move's user, is in its slot")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EffectMoment, RollId, Rolls, sample_battle};

    /// Ends the first turn of a battle with a Milotic on each bench, with the Pokémon at
    /// `waiting` revived where they fainted and waiting to switch back in, and p1a, the
    /// first of them, forced out as a Red Card hit by Future Sight would, so it's dragged
    /// out at the end of the turn. Gives what that gave back, the battle's state after,
    /// and the ids of p1a and p2a.
    fn drag_out_one_waiting(
        waiting: &[Position],
    ) -> (
        Result<(), StepError>,
        crate::BattleState,
        PokemonId,
        PokemonId,
    ) {
        let state = sample_battle::with_benches("leftovers");
        let mut battle = Battle::new(&state, Rolls::likeliest(), false);
        let at = |position| state.at(position).expect("on the field");
        let (p1a, p2a) = (at(Position::P1A), at(Position::P2A));
        let name = RollId {
            turn: battle.state.turn(),
            moment: Moment::Effect(EffectMoment {
                user: Position::P2A,
                effect: crate::Effect::Move(crate::MoveId::new("futuresight").expect("a move"))
                    .name(),
                target: None,
                hit: None,
                stage: None,
            }),
            occurrence: 1,
            question: Question::DraggedIn,
        };
        battle.forced_out.push((p1a, name));
        let returning: Vec<PokemonId> = waiting.iter().map(|&position| at(position)).collect();
        let result = come_back_after_turn(&mut battle, &returning);
        (result, battle.finish().state, p1a, p2a)
    }

    // Showdown's `switchIn` cancels the `instaswitch` of a Pokémon dragged out, so only the
    // other switches back in.
    #[test]
    fn a_revived_pokemon_dragged_out_at_the_end_of_the_turn_doesnt_switch_back_in() {
        let (result, state, p1a, p2a) = drag_out_one_waiting(&[Position::P1A, Position::P2A]);
        result.unwrap();
        assert_eq!(state.position(p1a), None);
        assert!(state.at(Position::P1A).is_some_and(|id| id != p1a));
        assert_eq!(state.position(p2a), Some(Position::P2A));
    }

    // With no `instaswitch` left, Showdown ends the turn as usual, which isn't ported here.
    #[test]
    fn every_revived_pokemon_dragged_out_is_unported() {
        let (result, ..) = drag_out_one_waiting(&[Position::P1A]);
        assert!(matches!(result, Err(StepError::Unported(_))));
    }
}
