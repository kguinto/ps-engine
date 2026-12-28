//! The step after Revival Blessing: its player's choice of which fainted Pokémon to
//! revive, the revival, and the rest of the turn. Showdown's `revivalblessing` action.
//!
//! Showdown asks with a switch request for the user's slot (`self_switch.rs`), and the
//! answer is read as a switch, slot by slot as in any switch request
//! (`revival_choice.rs`).
//!
//! The mark Revival Blessing put on its user's slot comes off once the Pokémon is
//! revived, as in Showdown (`moves/revivalblessing.rs`).
//!
//! The Pokémon comes back with half its HP, rounded down, and no status, written
//! `-heal|p1: Snorlax|117/235|[from] move: Revival Blessing`. Showdown doesn't sort or
//! name this action, but checks for waiting effects after it (`Update`), a moment named
//! after the user, before the rest of the turn is played (`turn.rs`).
//!
//! A Pokémon that fainted on the field this turn is still there, and can be revived.
//! Showdown then queues it to switch back in to its own place, ahead of the moves left,
//! and sorts the queue before it does, as it does before any move. The switch is like
//! any chosen one, Pursuit's chance included, with its effects on coming in, and cancels
//! the move it had left if it fainted before moving. Two revived at once, one on each
//! side (`both_revivals.rs`), are sorted by their Speed, and their effects on coming in
//! run together after both switches.
//!
//! With no move left in the turn, Showdown's queued switch comes after the end of the
//! turn, which runs with the Pokémon in its place but not active: it's named without
//! its position, and its ability and item do nothing, nor does anything change its HP or
//! stats.
//!
//! A battle won at that end of the turn ends before the switch, with the Pokémon still in
//! its slot but off the field, as Showdown leaves it (`BattleState::off_field_in_slot`).
//! It waits there too when the effects of a foe that came in before the revival ask for
//! a switch, as Emergency Exit after Stealth Rock, until that request's switches and
//! their effects are over (`replacements.rs`), and while a foe who passed is asked again
//! whom to revive, until it revives someone or the turn ends, through the moves left
//! after each pass (`both_revivals.rs`).
//!
//! The side can pass instead only when it has no one on the bench to bring in, as in any
//! switch request. Showdown's `pass` is no action: the user keeps its `switchFlag`, and
//! its slot the mark, so its player is asked again after each action that follows
//! (`switch_request.rs`), until it revives someone, the user faints, or the end of the
//! turn takes the mark off. The engine keeps the user marked through the step
//! (`Battle::revival_passed`), and a step that stops to ask again keeps the turn waiting
//! for Revival Blessing in the state, as after the move. Nothing sorts Showdown's queue
//! after a pass, since no action ran, so the moves left go in the order they had.
//!
//! Asked again together with the other side's switches, as after a foe's U-turn, the
//! player answers in the same request (`replacements.rs`). Showdown's switches go first,
//! then the revival, then the effects of those that came in, with a Pokémon revived
//! where it fainted still in its slot but not active, and then its switch back in. A
//! player who passes again is asked again after the first switch, before the others
//! (`RestOfTurn::switching`), and once they're all in, before their effects, and again
//! after them. A revival chosen with the switches waits, if the foe passed for a slot
//! while a Pokémon with HP left another, until the foe has been asked again for that
//! slot and its switch is made (`RestOfTurn::revived`). Asked again after the foe's own
//! Revival Blessing, both sides choose in one request (`both_revivals.rs`). With a move
//! moved up still to come, as by a Round whose user's Emergency Exit made the request,
//! the engine refuses the revival or the pass (`waiting_switch_in.rs`).

use std::borrow::Cow;

use crate::battle::Battle;
use crate::conditions::At;
use crate::send_out::{self, SwitchAction};
use crate::speed::{self, Precedence, Ranked};
use crate::state::{Progress, TurnQueue};
use crate::switch_request::{self, Ending};
use crate::{
    Arg, Choices, Effect, LineKind, Moment, MoveId, PokemonId, Position, Question, StepError,
    both_revivals, emergency_exit, end_of_turn, next_turn, replacements, revival_choice,
    self_switch, switch_in, turn, waiting_switch_in,
};

/// Whether the turn is waiting for whom to revive with Revival Blessing, and for nothing
/// else: a revival asked for together with switches is played with them
/// (`replacements.rs`).
pub(crate) fn waiting(battle: &Battle<'_>) -> bool {
    battle
        .state
        .rest_of_turn
        .as_ref()
        .is_some_and(|rest| rest.reviving.is_none() && battle.state.reviving().is_some())
}

/// Revives the Pokémon chosen, then plays the rest of the turn.
pub(crate) fn play(battle: &mut Battle<'_>, choices: &Choices) -> Result<(), StepError> {
    let rest = battle
        .state
        .rest_of_turn
        .clone()
        .expect("the turn is waiting for Revival Blessing");
    let side = rest.after.side;
    if choices.side(side.foe()).is_some() {
        return Err(StepError::InvalidChoice(format!(
            "{}: it has nothing to choose: the other side is choosing",
            side.foe()
        )));
    }
    // A foe's Pokémon revived where it fainted, waiting in its slot off the field to
    // switch back in, after the foe revived it while this player passed
    // (`both_revivals.rs`). It's in its slot but not active through this step until it
    // switches back in. Taken without a `Change`: an error ends the step, and its state
    // isn't used after.
    let waiting = battle.state.off_field_in_slot.take();
    battle.inactive_in_slot = waiting.into_iter().collect();
    let read = revival_choice::read(battle, rest.after, choices.side(side));
    battle.inactive_in_slot.clear();
    let revived = read?;
    battle.state.rest_of_turn = None;
    battle.update_speed()?;
    if let Some(waiting) = waiting {
        return both_revivals::asked_again(battle, rest.after, rest.queue, revived, waiting);
    }
    battle.add(LineKind::Spacer, Vec::new());
    go_on(
        battle,
        rest.after,
        rest.queue,
        rest.entering,
        &rest.switching,
        revived,
    )
}

/// Goes on after the switches asked for together with a revival passed on, as after a
/// foe's U-turn: the Pokémon at `at` revives `revived`, or its player passes again, while
/// the effects of the Pokémon in `entering` haven't run yet, and the switches in
/// `pending` are still to come. Showdown's switches for them (`instaswitch`) come before
/// the revival, and their effects (`runSwitch`) after it. A player who passes again is
/// asked again after the first switch, before the others and the effects, since Showdown
/// checks for a switch request after every action, and a revival chosen then goes ahead
/// of the switches left, as `commitChoices` puts the actions chosen ahead of the rest of
/// its queue.
pub(crate) fn after_switches(
    battle: &mut Battle<'_>,
    at: Position,
    queue: TurnQueue,
    entering: Vec<PokemonId>,
    pending: Vec<(SwitchAction, Option<MoveId>)>,
    revived: Option<PokemonId>,
) -> Result<(), StepError> {
    if revived.is_none() {
        battle.revival_passed = battle.state.at(at).into_iter().collect();
        if switch_request::ask(battle, None, Ending::Move(at), Some(queue.clone()))? {
            let rest = battle.state.rest_of_turn.as_mut().expect("it asked");
            rest.entering = entering;
            rest.switching = pending;
            return Ok(());
        }
    }
    go_on(battle, at, queue, entering, &pending, revived)
}

/// Revives the Pokémon chosen, or goes on after a pass, then makes the switches in
/// `pending`, runs the effects of the Pokémon in `entering` and of those, if any, and
/// plays the rest of the turn.
fn go_on(
    battle: &mut Battle<'_>,
    at: Position,
    queue: TurnQueue,
    mut entering: Vec<PokemonId>,
    pending: &[(SwitchAction, Option<MoveId>)],
    revived: Option<PokemonId>,
) -> Result<(), StepError> {
    // A move moved up by the action that asked for the switch would go before the
    // effects of those coming in, and Showdown sorts a Pokémon revived where it fainted
    // against it (`waiting_switch_in.rs`).
    waiting_switch_in::no_revival(&queue)?;
    let Some(revived) = revived else {
        return pass(battle, at, queue, entering, pending);
    };
    battle.revival_passed.clear();
    revive(battle, at, revived);
    let position = battle.state.position(revived);
    // Showdown queues the switch of one revived where it fainted at the end of its
    // queue, so the switches still to come, and the effects of those that came in
    // before the revival, go first, with it in its slot but not active.
    battle.inactive_in_slot = position.map(|_| revived).into_iter().collect();
    let mut queue = queue;
    let stopped = switch_then_run_entering(battle, &mut entering, pending, &mut queue);
    battle.inactive_in_slot.clear();
    if stopped? {
        // Their effects asked for a switch, as Emergency Exit does after hazards. Its
        // switch back in waits for that request, with the Pokémon in its slot but off
        // the field, as Showdown shows it (`replacements.rs`).
        if position.is_some() {
            battle.write_off_field_in_slot(revived);
        }
        return Ok(());
    }
    if battle.state.ended() {
        return Ok(());
    }
    match position {
        Some(_) => come_back_then_play(battle, queue, &[revived]),
        None => turn::play_moves(battle, queue.moves, true),
    }
}

/// Revives `revived` from the Revival Blessing user at `at`, as Showdown's
/// `revivalblessing` action: the revival itself, before Showdown checks for a win.
pub(crate) fn revive(battle: &mut Battle<'_>, at: Position, revived: PokemonId) {
    battle.moment = Moment::After(at);
    battle.write_marked_fainted(revived, false);
    // Showdown's `sethp`, which runs no event; coming up from 0 never crosses half for
    // Emergency Exit either.
    let hp = battle.state.pokemon(revived).stats().hp / 2;
    battle.set_hp(revived, hp);
    // Showdown names it off the field, even one that fainted there.
    let mut shown = battle.pokemon_ref(revived);
    shown.position = None;
    let args = vec![
        Arg::Pokemon(shown),
        Arg::Hp(battle.hp_info(revived)),
        Arg::from_effect(Effect::Move(self_switch::revival_blessing())),
    ];
    battle.add_with_hp(revived, LineKind::Heal, args);
    // Showdown takes the mark off its user's slot once the Pokémon is revived.
    battle.remove_condition(At::Slot(at, "revivalblessing"));
}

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

/// Goes on with the turn after its player passed on reviving anyone, keeping the user
/// at `at` marked to be asked again (`switch_request.rs`). Showdown runs no action for
/// the pass, so nothing comes before the next action, and the queue isn't sorted. That
/// action is the effects of the Pokémon in `entering`, if any, which Showdown sorts the
/// queue after, as after any action.
fn pass(
    battle: &mut Battle<'_>,
    at: Position,
    queue: TurnQueue,
    mut entering: Vec<PokemonId>,
    pending: &[(SwitchAction, Option<MoveId>)],
) -> Result<(), StepError> {
    // The next action is the next switch still to come, after which the player is asked
    // again, before the effects of those that came in.
    if !pending.is_empty() {
        if replacements::replace_in_order(battle, pending, true, &mut entering)? {
            return Ok(());
        }
        let mut queue = queue;
        replacements::cancel_actions(&mut queue, pending);
        return after_switches(battle, at, queue, entering, Vec::new(), None);
    }
    battle.revival_passed = battle.state.at(at).into_iter().collect();
    if entering.is_empty() {
        return turn::play_moves(battle, queue.moves, false);
    }
    if run_entering(battle, &entering, &queue)? || battle.state.ended() {
        return Ok(());
    }
    turn::play_moves(battle, queue.moves, true)
}

/// After a revival: the check for a win, then the switches in `pending`, which come
/// next in Showdown's queue, adding those coming in to `entering`, then the effects of
/// all of them ([`run_entering`]). Showdown checks for waiting effects (`Update`) after
/// the revival only when no `instaswitch` comes next, and otherwise after the last
/// switch. Says whether it stopped to ask for a switch.
fn switch_then_run_entering(
    battle: &mut Battle<'_>,
    entering: &mut Vec<PokemonId>,
    pending: &[(SwitchAction, Option<MoveId>)],
    queue: &mut TurnQueue,
) -> Result<bool, StepError> {
    if pending.is_empty() {
        if battle.after_action()? {
            return Ok(false);
        }
    } else {
        battle.resolve_faints(true, true)?;
        if battle.state.ended() || replacements::replace_in_order(battle, pending, true, entering)?
        {
            return Ok(false);
        }
        replacements::cancel_actions(queue, pending);
    }
    run_entering(battle, entering, queue)
}

/// Runs the effects of the Pokémon in `entering`, if any, which came in before a revival
/// or a pass, then checks them for Emergency Exit and asks for any switch, as after any
/// switch-in action (`replacements.rs`). Says whether it stopped to ask.
fn run_entering(
    battle: &mut Battle<'_>,
    entering: &[PokemonId],
    queue: &TurnQueue,
) -> Result<bool, StepError> {
    if entering.is_empty() {
        return Ok(false);
    }
    let before: Vec<(PokemonId, u16)> = entering
        .iter()
        .map(|id| (*id, battle.state.pokemon(*id).hp()))
        .collect();
    switch_in::run(battle, entering)?;
    if battle.state.ended() {
        return Ok(false);
    }
    battle.resolve_faints(true, true)?;
    if battle.state.ended() {
        return Ok(false);
    }
    emergency_exit::after_switch_in(battle, &before, Some(queue.clone()), None)
}

/// Switches the Pokémon revived where they fainted back in, as Showdown's queued
/// `instaswitch` for each, with moves still to come. The queue is sorted first, as before
/// any move: the switches go ahead of the moves, by the revived Pokémon's Speed, with a
/// tie settled by the `switch-order` roll, named after the last revival's user. The
/// moves left can only be those of the revived Pokémon, which fainted before moving, and
/// each is canceled as it switches in.
fn come_back(
    battle: &mut Battle<'_>,
    queue: &TurnQueue,
    returning: &[PokemonId],
) -> Result<(), StepError> {
    battle.update_speed()?;
    // Counted even for one revival, which has no tie: the harness counts each question
    // whose actions are in the queue every time Showdown sorts it, tie or not
    // (`parity/harness/src/queue-ties.ts`), and the switch back in is in the queue here,
    // so a later `switch-order` at this moment is numbered as the harness numbers it.
    let name = battle.count_moment(Question::SwitchOrder);
    turn::order(battle, &queue.moves)?;
    let returning = if returning.len() < 2 {
        returning.to_vec()
    } else {
        let mut keyed = Vec::new();
        for &id in returning {
            let speed = speed::action_speed(battle, id)?;
            let position = battle
                .state
                .position(id)
                .expect("a Pokémon revived where it fainted is in its slot");
            keyed.push(Ranked::new(Precedence::speed(speed), position));
        }
        battle
            .speed_sort(keyed, name)?
            .into_iter()
            .filter_map(|position| battle.state.at(position))
            .collect()
    };
    switch_back(battle, &returning)
}

/// Plays the end of the turn, then switches the Pokémon revived where they fainted back
/// in, in the order of their revivals, when no move is left in the turn. Showdown's
/// `addChoice` puts each `instaswitch` at the end of its queue, after the turn's
/// `residual` action, and nothing sorts the queue, which Showdown does only before a
/// move. The end of the turn runs with them still in their slots, but not active
/// (`Battle::inactive_in_slot`). Showdown resolves faints after it, with a check for a
/// win, as after any end of the turn, so a Pokémon that Perish Song's end knocks out
/// faints before the switch, and a win ends the battle before it. A battle won there
/// ends with the revived Pokémon in its slot but off the field
/// (`BattleState::off_field_in_slot`). Since an `instaswitch` comes next, Showdown
/// checks for neither waiting effects nor Emergency Exit after the end of the turn.
///
/// # Errors
///
/// `Unported` for a battle won there with two waiting, which the state can't hold, and
/// which can't happen.
pub(crate) fn come_back_after_turn(
    battle: &mut Battle<'_>,
    returning: &[PokemonId],
) -> Result<(), StepError> {
    battle.inactive_in_slot = returning.to_vec();
    let ended = end_of_turn::run(battle);
    battle.inactive_in_slot.clear();
    ended?;
    // The end of the turn takes the mark off the slot of a Pokémon whose player passed,
    // as in `turn.rs`.
    battle.revival_passed.clear();
    if !battle.state.ended() {
        battle.resolve_faints(true, true)?;
    }
    if battle.state.ended() {
        if let &[revived] = returning {
            battle.write_off_field_in_slot(revived);
            return Ok(());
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
    switch_back(battle, returning)?;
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
        let came = send_out::come_in(battle, revived, send_out::Entry::Switch);
        battle.inactive_in_slot.clear();
        came?;
        if i + 1 < returning.len() {
            battle.resolve_faints(true, true)?;
            if battle.state.ended() {
                return Ok(());
            }
        } else if battle.after_action()? {
            return Ok(());
        }
    }
    switch_in::run(battle, returning)?;
    battle.resolve_faints(true, true)?;
    Ok(())
}
