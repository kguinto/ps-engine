//! Replacing Pokémon that fainted, at the end of a turn, or that a move such as U-turn
//! switched out partway through one: the step that takes the players' choices of who
//! comes in, as Showdown's `instaswitch` actions, and goes on with the turn, or to the
//! next. After Revival Blessing, it plays the revival instead (`revival.rs`).
//!
//! A side is asked only for the slots it has to fill (`faint.rs` marks them), and its
//! choices are read as Showdown reads them (`replacement_choice.rs`).
//!
//! The switches go fastest first by the Speed of the Pokémon that fainted, with ties
//! settled by `t<turn>:end:switch-order`, since the turn is still at its end. A switch
//! partway through a turn is named after the move's user, `t<turn>:after-p1a:switch-order`,
//! and once its effects have run the rest of the turn is played (`turn.rs`). Each
//! Pokémon comes in, then their effects run together, as at the start of the battle,
//! except that a move moved up still to come, as by Round, goes before them
//! (`waiting_switch_in.rs`).
//! Showdown checks for waiting effects (`Update`) only after the last of them, before
//! those effects: a moment, as after any action. If a side passed for a slot while a
//! Pokémon with HP left another, it's asked again for that slot first, and the effects
//! wait for the Pokémon it brings in (`switch_request.rs`). White Herb's checks queued by
//! the move before 2026.6.17 run between that check and those effects
//! (`event_actions.rs`).
//!
//! The other side may be asked at the same time whom to revive with Revival Blessing,
//! after passing on it earlier in the turn. Showdown's switches go first, then the
//! revival, then the effects of those that came in (`revival.rs`). If those effects ask
//! for a switch, a Pokémon revived where it fainted waits in its slot, not active,
//! through that switch and the effects of the one coming in, then switches back in
//! before the moves left, or after the end of the turn.
//!
//! A Pokémon switched out loses the actions it had left in the turn, as Showdown's
//! `switchIn` cancels them, so it doesn't act if it's brought back in later in the turn.

use std::borrow::Cow;

use crate::battle::Battle;
use crate::choice_check::Sides;
use crate::send_out::{self, SwitchAction};
use crate::state::{Progress, RestOfTurn, SwitchCause, TurnQueue};
use crate::{
    Choices, Moment, MoveId, PokemonId, Position, StepError, both_revivals, emergency_exit,
    event_actions, next_turn, replacement_choice, revival, revival_choice, switch_back, switch_in,
    switch_request, turn, waiting_switch_in,
};

/// Brings in the replacements chosen for the slots marked in `slots`, then goes on with
/// the turn they stopped, or starts the next.
pub(crate) fn play(
    battle: &mut Battle<'_>,
    slots: [[bool; 2]; 2],
    choices: &Choices,
) -> Result<(), StepError> {
    if revival::waiting(battle) {
        return revival::play(battle, choices);
    }
    if both_revivals::waiting(battle) {
        return both_revivals::play(battle, choices);
    }
    // A Pokémon revived where it fainted, waiting in its slot off the field, stays there,
    // not active, until these switches and their effects are over, then switches back in.
    // Taken without a `Change`: an error ends the step, and its state isn't used after.
    let returning = battle.state.off_field_in_slot.take();
    battle.inactive_in_slot = returning.into_iter().collect();
    let played = play_switches(battle, slots, choices);
    battle.inactive_in_slot.clear();
    let stop = played?;
    let Some(returning) = returning else {
        return match stop {
            Stop::Play(queue) => turn::play_queue(battle, queue),
            Stop::Asked | Stop::Ended | Stop::TurnOver | Stop::Revived => Ok(()),
        };
    };
    match stop {
        Stop::Play(queue) => switch_back::come_back_then_play(battle, queue, &[returning]),
        // It keeps waiting, through the next request, or in its slot once the battle is
        // over, as Showdown leaves it.
        Stop::Asked | Stop::Ended => {
            battle.write_off_field_in_slot(returning);
            Ok(())
        }
        // Can't happen. It waits only for a request that the effects of a foe coming in
        // asked for before the moves left (`revival.rs`), so with the turn not over, and
        // every request that follows keeps it so: the turn goes on once they're in.
        Stop::TurnOver => Err(StepError::Unported(Cow::Borrowed(
            "a Pokémon revived with Revival Blessing waiting to switch back in when the turn ends",
        ))),
        // Can't happen. Its revival forgot the user that passed, and nothing between can
        // pass on another.
        Stop::Revived => Err(StepError::Unported(Cow::Borrowed(
            "a revival asked for while a Pokémon revived with Revival Blessing waits to switch back in",
        ))),
    }
}

/// Reads the choices as [`play`] does, for the sides read, without playing anything.
pub(crate) fn check(
    battle: &mut Battle<'_>,
    slots: [[bool; 2]; 2],
    choices: &Choices,
    sides: Sides,
) -> Result<(), StepError> {
    if revival::waiting(battle) {
        return revival::read(battle, choices, sides).map(drop);
    }
    if both_revivals::waiting(battle) {
        return both_revivals::read(battle, choices, sides).map(drop);
    }
    // As `play` takes it before reading the switches.
    battle.state.off_field_in_slot = None;
    read(battle, slots, choices, sides).map(drop)
}

/// The choices in a switch request that replaces Pokémon, of the sides read.
struct Read {
    /// Whom the side asked again whom to revive with Revival Blessing chose, if any is,
    /// and its choice is read: `Some(None)` if it passed again.
    #[expect(
        clippy::option_option,
        reason = "whether the revival was read, around the revival or a pass"
    )]
    revival: Option<Option<PokemonId>>,
    /// The other sides' replacements.
    switches: Vec<SwitchAction>,
}

/// Reads the choices of the sides read in a switch request that replaces Pokémon, with any
/// Pokémon waiting off the field in its slot already taken out of it (`play`): the
/// revival of a side asked again whom to revive, then every other side's replacements.
fn read(
    battle: &Battle<'_>,
    slots: [[bool; 2]; 2],
    choices: &Choices,
    sides: Sides,
) -> Result<Read, StepError> {
    let rest = battle.state.rest_of_turn.as_ref();
    // A revival passed on with Revival Blessing, asked for again with these switches.
    let reviving = rest.and_then(|rest| rest.reviving);
    let revival = reviving
        .filter(|at| sides.includes(at.side))
        .map(|at| revival_choice::read(battle, at, choices.side(at.side)))
        .transpose()?;
    let switches =
        replacement_choice::read_switches(battle, rest, slots, choices, reviving, sides)?;
    Ok(Read { revival, switches })
}

/// Why [`play_switches`] stopped.
enum Stop {
    /// The rest of the turn is to be played now.
    Play(TurnQueue),
    /// Another switch request is waiting: the effects of a Pokémon that came in asked
    /// for one, or a side passed for a slot while a Pokémon with HP left another.
    Asked,
    /// The battle is over.
    Ended,
    /// Nothing was left of the turn: the fainted are to be replaced, or the next turn
    /// has started.
    TurnOver,
    /// A revival passed on was asked for again with the switches, and `revival.rs` went
    /// on from there.
    Revived,
}

/// Brings in the replacements, as [`play`] does, and says why it stopped: with the rest
/// of the turn to be played now, or with the step over.
fn play_switches(
    battle: &mut Battle<'_>,
    slots: [[bool; 2]; 2],
    choices: &Choices,
) -> Result<Stop, StepError> {
    let Read { revival, switches } = read(battle, slots, choices, Sides::Both)?;
    let mut rest = battle.state.rest_of_turn.clone();
    let reviving = rest.as_ref().and_then(|rest| rest.reviving);
    // A revival chosen in an earlier request of this switch, still to come.
    let chosen = rest.as_ref().and_then(|rest| rest.revived);
    let passed = switch_request::passed(battle, slots, &switches);
    let waiting = rest
        .as_ref()
        .map(|rest| rest.entering.clone())
        .unwrap_or_default();
    battle.state.rest_of_turn = None;
    battle.update_speed()?;
    // A switch partway through the turn is named after the Pokémon whose move made it,
    // or the moment Emergency Exit acted at.
    battle.moment = match &rest {
        None => Moment::End,
        Some(rest) => match rest.cause {
            SwitchCause::ExitAtEnd => Moment::End,
            SwitchCause::Move(_) | SwitchCause::Action => Moment::After(rest.after),
            SwitchCause::ExitOnSwitchIn => Moment::SwitchIn,
        },
    };
    let switches = turn::switch_order(battle, switches)?;
    battle.add(crate::LineKind::Spacer, Vec::new());
    let mut switches = with_moves(battle, rest.as_ref(), switches);
    // A player who passed on reviving again is asked again after the first switch, as
    // Showdown checks for a switch request after each `instaswitch`; the others wait.
    let pending = if revival == Some(None) && switches.len() > 1 {
        switches.split_off(1)
    } else {
        Vec::new()
    };
    let mut entering = Vec::new();
    if replace_in_order(battle, &switches, pending.is_empty(), &mut entering)? {
        return Ok(Stop::Ended);
    }
    if let Some(rest) = rest.as_mut() {
        cancel_actions(&mut rest.queue, &switches);
    }
    let revived = revival.flatten();
    // A side asked again for slots it passed for is asked before a revival chosen in this
    // request, which Showdown keeps in its queue, after the switch the side chooses.
    if let (Some(at), Some(revived), Some(passed)) = (reviving, revived, passed) {
        let mut kept = rest.expect("a revival is asked for partway through the turn");
        kept.entering.extend(entering);
        kept.reviving = None;
        kept.revived = Some((at, revived));
        battle.state.rest_of_turn = Some(kept);
        battle.state.progress = Progress::Switch(passed);
        return Ok(Stop::Asked);
    }
    if let Some((at, revived)) = chosen {
        let rest = rest.expect("a revival is asked for partway through the turn");
        entering.extend(waiting);
        revival::after_switches(battle, at, rest.queue, entering, Vec::new(), Some(revived))?;
        return Ok(Stop::Revived);
    }
    if let Some(at) = reviving {
        let rest = rest.expect("a revival is asked for partway through the turn");
        entering.extend(waiting);
        return revive_after_switches(battle, at, rest, entering, pending, revived, passed);
    }
    if let Some(passed) = passed {
        let mut kept = rest.expect("only a Pokémon marked to switch out leaves with HP");
        kept.entering.extend(entering);
        battle.state.rest_of_turn = Some(kept);
        battle.state.progress = Progress::Switch(passed);
        return Ok(Stop::Asked);
    }
    entering.extend(waiting);
    come_in(battle, rest, &entering)
}

/// After the switch lines of those coming in, `entering`: White Herb's queued checks,
/// their effects of coming in, then the rest of the turn, if any. Their effects wait
/// instead behind a move moved up still to come.
fn come_in(
    battle: &mut Battle<'_>,
    mut rest: Option<RestOfTurn>,
    entering: &[PokemonId],
) -> Result<Stop, StepError> {
    // White Herb's checks queued by the move before 2026.6.17 run now, after the switch
    // lines and before the effects of those coming in, whose `runSwitch` action Showdown
    // queues behind them (`event_actions.rs`).
    if event_actions::run_kept(battle, rest.as_mut().map(|rest| &mut rest.queue))? {
        return Ok(Stop::Ended);
    }
    // A move moved up still to come goes before their effects, which wait for it
    // (`waiting_switch_in.rs`).
    if waiting_switch_in::defer(battle, rest.as_ref(), entering)? {
        let rest = rest.expect("only the rest of a turn has a move moved up");
        return Ok(Stop::Play(rest.queue));
    }
    let before: Vec<(PokemonId, u16)> = entering
        .iter()
        .map(|id| (*id, battle.state.pokemon(*id).hp()))
        .collect();
    // With nothing left of the turn, Showdown's queue is empty once their `runSwitch`
    // actions are taken from it.
    battle.nothing_queued = rest.as_ref().is_none_or(|rest| rest.turn_ended);
    switch_in::run(battle, entering)?;
    battle.nothing_queued = false;
    if battle.state.ended() {
        return Ok(Stop::Ended);
    }
    battle.resolve_faints(true, true)?;
    if battle.state.ended() {
        return Ok(Stop::Ended);
    }
    let queue = rest.filter(|rest| !rest.turn_ended).map(|rest| rest.queue);
    // With nothing left of the turn, Showdown marks the fainted to be replaced before
    // the `EmergencyExit` event.
    let fainted = if queue.is_none() {
        battle.mark_for_replacement()
    } else {
        None
    };
    if emergency_exit::after_switch_in(battle, &before, queue.clone(), fainted)? {
        return Ok(Stop::Asked);
    }
    if let Some(queue) = queue {
        return Ok(Stop::Play(queue));
    }
    if let Some(slots) = fainted {
        battle.state.progress = Progress::Switch(slots);
        return Ok(Stop::TurnOver);
    }
    next_turn::begin(battle)?;
    Ok(Stop::TurnOver)
}

/// Each switch with the move that switched out the Pokémon leaving, if any: the move of
/// the Pokémon whose action it was, or of another that used a move during it, as one
/// that bounced Parting Shot back with Magic Bounce.
fn with_moves(
    battle: &Battle<'_>,
    rest: Option<&RestOfTurn>,
    switches: Vec<SwitchAction>,
) -> Vec<(SwitchAction, Option<MoveId>)> {
    switches
        .into_iter()
        .map(|switch| {
            let position = battle.state.position(switch.user);
            let by = rest.and_then(|rest| {
                let position = position?;
                if position == rest.after {
                    return rest.cause.the_move();
                }
                rest.others_by_move
                    .iter()
                    .find(|&&(at, _)| at == position)
                    .map(|&(_, by)| by)
            });
            (switch, by)
        })
        .collect()
}

/// Goes on after the switches asked for together with a revival passed on, by the
/// Pokémon at `at`: to the revival, or to asking again a player who passed again
/// (`revival.rs`), with `pending` the switches still to come.
fn revive_after_switches(
    battle: &mut Battle<'_>,
    at: Position,
    rest: RestOfTurn,
    entering: Vec<PokemonId>,
    pending: Vec<(SwitchAction, Option<MoveId>)>,
    revived: Option<PokemonId>,
    passed: Option<[[bool; 2]; 2]>,
) -> Result<Stop, StepError> {
    // A side asked again for slots it passed for is asked in the same request as
    // the player who passed on reviving again, as Showdown's `runAction` finds both
    // marked after the switch.
    if let (None, Some(mut again)) = (revived, passed) {
        let slot = battle
            .state
            .slots()
            .iter()
            .position(|&slot| slot == at.slot)
            .expect("Revival Blessing's user is on the field");
        again[at.side.index()][slot] = true;
        battle.revival_passed = battle.state.at(at).into_iter().collect();
        battle.state.progress = Progress::Switch(again);
        battle.state.rest_of_turn = Some(RestOfTurn {
            entering,
            reviving: Some(at),
            ..rest
        });
        return Ok(Stop::Asked);
    }
    revival::after_switches(battle, at, rest.queue, entering, pending, revived)?;
    Ok(Stop::Revived)
}

/// Makes the switches in `switches`, in order, each with the move that switched out the
/// Pokémon leaving, if any, adding those coming in to `entering`, as Showdown's
/// `instaswitch` actions. It checks for waiting effects (`Update`) after the last only if
/// `update` says so: Showdown skips it when another `instaswitch` comes next. Says
/// whether the battle ended.
pub(crate) fn replace_in_order(
    battle: &mut Battle<'_>,
    switches: &[(SwitchAction, Option<MoveId>)],
    update: bool,
    entering: &mut Vec<PokemonId>,
) -> Result<bool, StepError> {
    for (i, &(switch, by)) in switches.iter().enumerate() {
        let position = battle
            .state
            .position(switch.user)
            .expect("it's on the field");
        battle.moment = Moment::After(position);
        send_out::replace(battle, switch, by)?;
        entering.push(switch.target);
        battle.resolve_faints(true, true)?;
        if battle.state.ended() {
            return Ok(true);
        }
        if update && i + 1 == switches.len() {
            battle.check_waiting()?;
        }
    }
    Ok(false)
}

/// Drops from `queue` the actions of the Pokémon that `switches` switched out, as
/// Showdown's `switchIn` cancels those of the Pokémon leaving, so that one brought back
/// in later in the turn, when its side is asked again for a slot it passed for, doesn't
/// act.
pub(crate) fn cancel_actions(queue: &mut TurnQueue, switches: &[(SwitchAction, Option<MoveId>)]) {
    let left = |id: &PokemonId| switches.iter().any(|(switch, _)| switch.user == *id);
    queue.moves.retain(|(action, _)| !left(&action.user));
    queue.switches.retain(|switch| !left(&switch.user));
    queue.megas.retain(|id| !left(id));
    queue.charges.retain(|id| !left(id));
}
