//! The step after Revival Blessing: its player's choice of which fainted Pokémon to
//! revive, the revival, and the rest of the turn. Showdown's `revivalblessing` action.
//!
//! Showdown asks with a switch request for the user's slot (`self_switch.rs`), and reads
//! the answer as a switch, slot by slot as in any switch request (`replacements.rs`): a
//! switch passes over the partner's slot, which isn't asked, and the partner's slot may
//! also be named with `pass` in its place, as in `switch 3, pass` from the left slot.
//! After the user's slot only `pass` can follow; anything else there is one choice too
//! many. The choice has to name a Pokémon of the side's that has fainted; one that hasn't
//! is refused as invalid. `default` picks the first that has fainted, in the lineup's
//! order.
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
//! any chosen one, Pursuit's chance included, with its effects on coming in.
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
//! their effects are over (`replacements.rs`).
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
//! player who passes again is asked again once they're in, before their effects, and
//! again after them.

use crate::battle::Battle;
use crate::conditions::At;
use crate::send_out;
use crate::state::{Progress, TurnQueue};
use crate::switch_request::{self, Ending};
use crate::{
    Arg, Choices, Effect, LineKind, Moment, PokemonId, Position, Question, SideChoice, SideId,
    SlotChoice, StepError, emergency_exit, end_of_turn, next_turn, self_switch, switch_in, turn,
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
    let revived = read(battle, rest.after, choices.side(side))?;
    battle.state.rest_of_turn = None;
    battle.update_speed()?;
    battle.add(LineKind::Spacer, Vec::new());
    go_on(battle, rest.after, rest.queue, &rest.entering, revived)
}

/// Goes on after the switches asked for together with a revival passed on, as after a
/// foe's U-turn: the Pokémon at `at` revives `revived`, or its player passes again, while
/// the effects of the Pokémon in `entering` haven't run yet. Showdown's switches for them
/// (`instaswitch`) come before the revival, and their effects (`runSwitch`) after it. A
/// player who passes again is asked again as soon as they're in, before their effects,
/// since Showdown checks for a switch request after every action.
pub(crate) fn after_switches(
    battle: &mut Battle<'_>,
    at: Position,
    queue: TurnQueue,
    entering: Vec<PokemonId>,
    revived: Option<PokemonId>,
) -> Result<(), StepError> {
    if revived.is_none() {
        battle.revival_passed = battle.state.at(at);
        if switch_request::ask(battle, None, Ending::Move(at), Some(queue.clone()))? {
            let rest = battle.state.rest_of_turn.as_mut().expect("it asked");
            rest.entering = entering;
            return Ok(());
        }
    }
    go_on(battle, at, queue, &entering, revived)
}

/// Revives the Pokémon chosen, or goes on after a pass, then runs the effects of the
/// Pokémon in `entering`, if any, and plays the rest of the turn.
fn go_on(
    battle: &mut Battle<'_>,
    at: Position,
    queue: TurnQueue,
    entering: &[PokemonId],
    revived: Option<PokemonId>,
) -> Result<(), StepError> {
    let Some(revived) = revived else {
        return pass(battle, at, queue, entering);
    };
    battle.revival_passed = None;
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
    if battle.after_action()? {
        return Ok(());
    }
    let position = battle.state.position(revived);
    // Showdown queues the switch of one revived where it fainted at the end of its
    // queue, so the effects of those that came in before the revival run first, with
    // it in its slot but not active.
    battle.inactive_in_slot = position.map(|_| revived);
    let stopped = run_entering(battle, entering, &queue);
    battle.inactive_in_slot = None;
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
        Some(_) => come_back_then_play(battle, queue, revived),
        None => turn::play_moves(battle, queue.moves, true),
    }
}

/// Switches a Pokémon revived where it fainted back in, then plays the moves left in
/// `queue`: before them, or after the end of the turn if none are left, as Showdown's
/// `instaswitch` for it comes at the end of its queue.
pub(crate) fn come_back_then_play(
    battle: &mut Battle<'_>,
    queue: TurnQueue,
    revived: PokemonId,
) -> Result<(), StepError> {
    let position = battle
        .state
        .position(revived)
        .expect("a Pokémon revived where it fainted is in its slot");
    if queue.moves.is_empty() {
        return come_back_after_turn(battle, revived, position);
    }
    come_back(battle, &queue, revived, position)?;
    if battle.state.ended() {
        return Ok(());
    }
    turn::play_moves(battle, queue.moves, true)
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
    entering: &[PokemonId],
) -> Result<(), StepError> {
    battle.revival_passed = battle.state.at(at);
    if entering.is_empty() {
        return turn::play_moves(battle, queue.moves, false);
    }
    if run_entering(battle, entering, &queue)? || battle.state.ended() {
        return Ok(());
    }
    turn::play_moves(battle, queue.moves, true)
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

/// Switches a Pokémon revived where it fainted back in, as Showdown's queued
/// `instaswitch` for it, with moves still to come. The queue is sorted first, as before
/// any move, though the switch goes first whatever the order.
fn come_back(
    battle: &mut Battle<'_>,
    queue: &TurnQueue,
    revived: PokemonId,
    position: Position,
) -> Result<(), StepError> {
    battle.update_speed()?;
    battle.count_moment(Question::SwitchOrder);
    turn::order(battle, &queue.moves)?;
    switch_back(battle, revived, position)
}

/// Plays the end of the turn, then switches a Pokémon revived where it fainted back in,
/// when no move is left in the turn. Showdown's `addChoice` puts the `instaswitch` at the
/// end of its queue, after the turn's `residual` action, and nothing sorts the queue,
/// which Showdown does only before a move. The end of the turn runs with the Pokémon
/// still in its slot, but not active (`Battle::inactive_in_slot`). Showdown resolves
/// faints after it, with a check for a win, as after any end of the turn, so a Pokémon
/// that Perish Song's end knocks out faints before the switch, and a win ends the battle
/// before it. A battle won there ends with the revived Pokémon in its slot but off the
/// field (`BattleState::off_field_in_slot`). Since an `instaswitch` comes next, Showdown
/// checks for neither waiting effects nor Emergency Exit after the end of the turn.
fn come_back_after_turn(
    battle: &mut Battle<'_>,
    revived: PokemonId,
    position: Position,
) -> Result<(), StepError> {
    battle.inactive_in_slot = Some(revived);
    let ended = end_of_turn::run(battle);
    battle.inactive_in_slot = None;
    ended?;
    if !battle.state.ended() {
        battle.resolve_faints(true, true)?;
    }
    if battle.state.ended() {
        battle.write_off_field_in_slot(revived);
        return Ok(());
    }
    switch_back(battle, revived, position)?;
    if battle.state.ended() {
        return Ok(());
    }
    if let Some(slots) = battle.mark_for_replacement() {
        battle.state.progress = Progress::Switch(slots);
        return Ok(());
    }
    next_turn::begin(battle)
}

/// The switch of a Pokémon revived where it fainted, back in to its own place, like any
/// chosen one, Pursuit's chance included, with its effects on coming in.
fn switch_back(
    battle: &mut Battle<'_>,
    revived: PokemonId,
    position: Position,
) -> Result<(), StepError> {
    battle.moment = Moment::After(position);
    // Pursuit's chance, then the check for waiting effects after it.
    battle.check_waiting()?;
    battle.leave_field(revived);
    send_out::come_in(battle, revived, send_out::Entry::Switch)?;
    if battle.after_action()? {
        return Ok(());
    }
    switch_in::run(battle, &[revived])?;
    battle.resolve_faints(true, true)?;
    Ok(())
}

/// The Pokémon the side chose to revive, read as Showdown's `choose` reads a switch
/// request in which only the user's slot is asked, or `None` if it passed.
///
/// The choices are read slot by slot from the left. A switch, or `default`, passes over
/// the slots that aren't asked to reach the user's, so `switch 3` alone answers for
/// either slot, and `switch 3, pass` from the left or `pass, switch 3` from the right
/// name the other slot too. Once the user's slot is answered, only `pass` can follow, for
/// a slot after it. `default` answers for every slot left, so it ends the list: anything
/// after it is refused. The user's slot can pass only when the side has no one on the
/// bench to bring in, as in any switch request.
pub(crate) fn read(
    battle: &Battle<'_>,
    at: Position,
    choice: Option<&SideChoice>,
) -> Result<Option<PokemonId>, StepError> {
    let side = at.side;
    let invalid = |why: &str| StepError::InvalidChoice(format!("{side}: {why}"));
    let list = match choice {
        Some(SideChoice::Slots(list)) => list,
        Some(SideChoice::Team(_)) => {
            return Err(invalid("it can only choose a team at team preview"));
        }
        None => return Err(invalid("it has to choose a fainted Pokémon to revive")),
    };
    let active = battle.state.active_per_side();
    if list.len() > active {
        return Err(invalid(&format!(
            "it chose for {} Pokémon, but has {active} slots",
            list.len()
        )));
    }
    let asked = battle
        .state
        .slots()
        .iter()
        .position(|&slot| slot == at.slot)
        .expect("Revival Blessing's user is on the field");
    // The slot the next choice is for.
    let mut index = 0;
    let mut revived = None;
    let mut passed = false;
    for &slot in list {
        match slot {
            SlotChoice::Pass => {
                if index >= active {
                    return Err(invalid("it chose for more slots than it has"));
                }
                if index == asked {
                    if battle.can_bring_in(side) {
                        return Err(invalid("it has to choose a fainted Pokémon to revive"));
                    }
                    passed = true;
                }
                index += 1;
            }
            // Showdown's `default` finishes the whole choice, and does nothing once the
            // user's slot is answered.
            SlotChoice::Default => {
                if index <= asked {
                    revived = Some(pick(battle, side, None)?);
                }
                index = active;
            }
            SlotChoice::Switch(place) => {
                if index > asked {
                    return Err(invalid("it chose more switches than it has slots to fill"));
                }
                revived = Some(pick(battle, side, Some(place))?);
                index = asked + 1;
            }
            SlotChoice::Move { .. } => {
                return Err(invalid(
                    "it has to choose a fainted Pokémon to revive, not a move",
                ));
            }
        }
    }
    match revived {
        Some(id) => Ok(Some(id)),
        None if passed => Ok(None),
        None => Err(invalid("it has to choose a fainted Pokémon to revive")),
    }
}

/// The fainted Pokémon at `place` in the side's lineup, or the first that has fainted.
fn pick(battle: &Battle<'_>, side: SideId, place: Option<u8>) -> Result<PokemonId, StepError> {
    let invalid = |why: &str| StepError::InvalidChoice(format!("{side}: {why}"));
    let lineup = battle.state.side(side).lineup();
    let fainted = |place: usize| {
        battle.fainted(PokemonId {
            side,
            index: lineup[place],
        })
    };
    let place = match place {
        None => (0..lineup.len())
            .find(|&place| fainted(place))
            .expect("Revival Blessing fails unless someone has fainted (its `try_hit`)"),
        Some(place) => {
            let place = usize::from(place);
            if place >= lineup.len() {
                return Err(invalid(&format!(
                    "there's no Pokémon in place {} to revive",
                    place + 1
                )));
            }
            if !fainted(place) {
                return Err(invalid("it has to choose a fainted Pokémon to revive"));
            }
            place
        }
    };
    Ok(PokemonId {
        side,
        index: lineup[place],
    })
}
