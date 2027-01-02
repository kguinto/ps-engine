//! Playing a turn: Showdown's `commitChoices` and `turnLoop`, for turns in which every
//! Pokémon on the field uses a move or switches out.
//!
//! Counter and Mirror Coat start their conditions first, just after the turn's first
//! event, in their own order (`before_turn.rs`).
//!
//! Switches go next, fastest first by the Speed of the Pokémon leaving, in the order
//! set when choices are made, with ties settled by `t3:start:switch-order`. Each Pokémon
//! coming in has its effects run straight away (`switch_in.rs`), before the next switch.
//! One that leaves by Emergency Exit then stops the turn until its player chooses who
//! comes in, and the turn goes on with the switches left (`emergency_exit.rs`). So can one
//! leaving at the end of the turn, before the next starts.
//!
//! Pokémon that chose to Mega Evolve do so next, before any move, in their own order
//! (`mega.rs`). Then moves such as Chilly Reception do what they do before any move, in
//! their own order too (`priority_charge.rs`).
//!
//! When choices are made, each move gets a fraction of priority, fixed for the turn, from
//! the `FractionalPriority` event (`move_priority.rs`), as Quick Claw's roll can raise
//! it, saying so before the turn's first line.
//!
//! Moves go in order of priority, worked out at each sort by the `ModifyPriority` event,
//! then of Speed. Showdown sorts the moves still to come before each one, after
//! recording everyone's Speed again, so a Pokémon whose Speed changed partway through
//! the turn moves at its new Speed. Pokémon with the same
//! priority and Speed are tied, and the tie is settled again at each sort, by the roll
//! for that moment: `t3:start:move-order` before the first move, and
//! `t3:after-p1a:move-order` after the move, or Mega Evolution, of whoever is in `p1a`.
//! A Pokémon that has fainted doesn't move, and its skipped move isn't followed by a sort:
//! the next goes by the order already made. A move can move up an action still to come,
//! as Round does, or add one, as Instruct does, which goes ahead of every other move at
//! the next sort (`prioritized.rs`); a Pokémon can then have two moves to come. Quash
//! sends one to the back instead, behind every other move at the next sort
//! (`quashed.rs`). As each action ends, the move still active becomes the battle's last
//! move (`last_move.rs`).
//!
//! A Pokémon a move forced out, as with Roar, is dragged out once the move's action is
//! over, before anyone faints (`drag.rs`), and one that Red Card forced out at the end of
//! the turn, as when Future Sight hits its holder, once the end of the turn is over. If it
//! hadn't moved yet, its move is canceled, as is the move of a Pokémon Gravity brings down
//! from Bounce (`two_turn.rs`).
//! A move that switches its user out, as U-turn does, stops the turn there until its
//! player chooses who comes in (`self_switch.rs`), and the turn then goes on. If a move
//! moved up is still to come then, it goes before the effects of those who came in, which
//! run once it has gone, before the next move (`waiting_switch_in.rs`).
//!
//! Before 2026.6.17, White Herb adds an action of its own to the turn after every move
//! while its holder is on the field, which runs once the move's action is over, ahead of
//! the moves still to come, and those are sorted again only after it, except a move
//! moved up and Counter's own action after Encore, which go before it
//! (`event_actions.rs`).
//!
//! After the turn's first event, and after each switch, Mega Evolution and move, Showdown
//! checks for effects that are waiting to act (`Update`), such as Trace with nobody to
//! copy yet. Each check is a moment, counted whether or not anything acts, so that later
//! rolls are named as the harness names them. The sorting of moves when choices are made
//! is settled again before the first move, so it isn't a moment.

use std::borrow::Cow;

use crate::battle::Battle;
use crate::choice_check::Sides;
use crate::conditions::commanding;
use crate::moves::encore::Charges;
use crate::send_out::{self, SwitchAction};
use crate::speed::{Precedence, Ranked};
use crate::state::{Progress, TurnQueue};
use crate::turn_choice::{self, TurnAction};
use crate::use_move::{self, Chosen, MoveAction};
use crate::{
    Choices, Effect, LineKind, Moment, PokemonId, Position, Question, StepError, before_turn, drag,
    emergency_exit, end_of_turn, event_actions, mega, move_priority, moves, next_turn,
    priority_charge, self_switch, speed, switch_back, switch_in, waiting_switch_in,
};

/// Plays a turn, and asks for the next one's moves.
pub(crate) fn play(battle: &mut Battle<'_>, choices: &Choices) -> Result<(), StepError> {
    let chosen = turn_choice::read(battle, choices, Sides::Both)?;
    let (actions, switches) = split_actions(battle, chosen);
    // Some moves add actions of their own before the turn's moves, which changes when
    // things happen, so every move has to be one the engine can use before any is.
    for action in &actions {
        if let Chosen::Move(id) = action.id {
            moves::usable(battle, id)?;
        }
        if action.mega {
            mega::usable(battle, action.user)?;
        }
    }
    battle.update_speed()?;
    let mut fractional = Vec::new();
    for action in &actions {
        fractional.push(move_priority::fractional(battle, action.user, action.id)?);
    }
    let megas: Vec<PokemonId> = actions
        .iter()
        .filter(|action| action.mega)
        .map(|action| action.user)
        .collect();
    let actions: Vec<(MoveAction, i8)> = actions.into_iter().zip(fractional).collect();
    // Showdown sorts them all in one queue: the actions of moves such as Counter first,
    // then switches, then Mega Evolutions.
    let move_actions: Vec<MoveAction> = actions.iter().map(|(action, _)| *action).collect();
    let before_turn = before_turn::order(battle, &move_actions)?;
    let switches = switch_order(battle, switches)?;
    let megas = mega::order(battle, &megas)?;
    let charges = priority_charge::order(battle, &move_actions)?;
    battle.pending = actions.iter().map(|(action, _)| action.user).collect();
    battle.moment = Moment::Start;
    battle.add(LineKind::Spacer, Vec::new());
    // The turn's first event, then the check for waiting effects after it.
    battle.check_waiting()?;
    before_turn::run(battle, &before_turn)?;
    play_queue(
        battle,
        TurnQueue {
            switches,
            megas,
            charges: charges.into_iter().map(|(user, _)| user).collect(),
            moves: actions,
            white_herb_checks: Vec::new(),
        },
    )
}

/// Whether a move moved up to go next, as After You's target, is among `actions`: one
/// Quash sent to the back has lost its place.
pub(crate) fn moved_up_to_come(actions: &[(MoveAction, i8)]) -> bool {
    actions
        .iter()
        .any(|(action, _)| action.moved_up.is_some() && !action.quashed)
}

/// The turn's moves and switches, apart. Each move notes who's at its target, as its
/// original target, as Showdown's `resolveAction` does as choices are made, before anyone
/// switches. A move aimed at random keeps its target only while that Pokémon is still
/// there (`targets::kept_target`), and takes a missing note as keeping whoever is, so
/// every move with a target has to be noted here.
fn split_actions(
    battle: &Battle<'_>,
    chosen: Vec<TurnAction>,
) -> (Vec<MoveAction>, Vec<SwitchAction>) {
    let mut actions = Vec::new();
    let mut switches = Vec::new();
    for action in chosen {
        match action {
            TurnAction::Move(mut action) => {
                action.original_target = action.target.and_then(|at| battle.state.at(at));
                crate::first_pick::note(battle, &mut action);
                actions.push(action);
            }
            TurnAction::Switch(action) => switches.push(action),
        }
    }
    (actions, switches)
}

/// The rest of a turn from its switches: they go first, then Mega Evolutions, charge
/// hooks and moves (`play_moves`). A Pokémon that leaves by Emergency Exit as it comes
/// in stops the turn until its player has chosen who comes in (`emergency_exit.rs`);
/// the step that takes the choice brings them in and comes back here with what's left.
pub(crate) fn play_queue(battle: &mut Battle<'_>, queue: TurnQueue) -> Result<(), StepError> {
    let TurnQueue {
        switches,
        megas,
        charges,
        moves: actions,
        white_herb_checks,
    } = queue;
    // White Herb's checks run as the turn goes on after a switch partway through it,
    // before the effects of the Pokémon coming in (`replacements.rs`), so none is left.
    if !white_herb_checks.is_empty() {
        return Err(StepError::Unported(Cow::Borrowed(
            "White Herb's queued check kept past the switch partway through the turn, before 2026.6.17",
        )));
    }
    battle.pending = actions.iter().map(|(action, _)| action.user).collect();
    let mut switches = switches.into_iter();
    while let Some(switch) = switches.next() {
        battle.moment = Moment::After(position(battle, switch.user));
        send_out::switch(battle, switch)?;
        if battle.after_action()? {
            return Ok(());
        }
        let before = battle.state.pokemon(switch.target).hp();
        switch_in::run(battle, &[switch.target])?;
        if battle.state.ended() {
            return Ok(());
        }
        let rest = TurnQueue {
            switches: switches.clone().collect(),
            megas: megas.clone(),
            charges: charges.clone(),
            moves: actions.clone(),
            white_herb_checks: Vec::new(),
        };
        if emergency_exit::after_switch_in(battle, &[(switch.target, before)], Some(rest), None)? {
            return Ok(());
        }
    }

    for user in megas {
        // Commander cancels everything its holder chose (`conditions/commanding.rs`).
        if commanding::is_commanding(battle, user) {
            continue;
        }
        battle.moment = Moment::After(position(battle, user));
        mega::run(battle, user)?;
        battle.check_waiting()?;
    }

    for user in charges {
        let Some(at) = battle.state.position(user) else {
            continue;
        };
        let charge = actions
            .iter()
            .find_map(|(action, _)| match action.id {
                Chosen::Move(id) if action.user == user => moves::charge(id),
                _ => None,
            })
            .expect("a Pokémon with a charge hook has a move with one");
        battle.moment = Moment::After(at);
        priority_charge::run(battle, user, charge)?;
    }

    play_moves(battle, actions, true)
}

/// The rest of a turn from its moves: the moves still to come, in order, then the end of
/// the turn. A move that switches its user out, such as U-turn, stops the turn partway
/// until its player has chosen who comes in (`self_switch.rs`); the step that takes the
/// choice brings them in and comes back here with the moves left.
///
/// The moves are sorted before each, as Showdown sorts its queue after each action,
/// unless `sort` is false, for the first: Showdown doesn't sort after an action that
/// stopped for a switch request, so the queue isn't sorted again before the next move
/// when a player passes on Revival Blessing, which runs no action (`revival.rs`).
pub(crate) fn play_moves(
    battle: &mut Battle<'_>,
    mut actions: Vec<(MoveAction, i8)>,
    mut sort: bool,
) -> Result<(), StepError> {
    // Commander cancels the moves of a Pokémon that went inside its partner's mouth this
    // turn, before they're sorted (`conditions/commanding.rs`).
    actions.retain(|(action, _)| !commanding::is_commanding(battle, action.user));
    battle.pending = actions.iter().map(|(action, _)| action.user).collect();
    // Showdown doesn't sort its queue again after an action that didn't run, as a fainted
    // Pokémon's move.
    loop {
        // Showdown cancels the move of a Pokémon dragged out before it moved.
        actions.retain(|(action, _)| battle.state.position(action.user).is_some());
        // A Pokémon revived where it fainted switches back in when the queue's sort puts
        // it next (`switch_back.rs`).
        if switch_back::before_next(battle, &mut actions, &mut sort)? {
            return Ok(());
        }
        // The effects of Pokémon that came in behind a move moved up run once it's gone,
        // as an action of their own, which the queue is sorted after.
        if let Some(stopped) = waiting_switch_in::run_due(battle, &actions)? {
            if stopped {
                return Ok(());
            }
            sort = true;
        }
        if actions.is_empty() {
            break;
        }
        if sort {
            battle.update_speed()?;
            actions = order(battle, &actions)?;
            // White Herb's checks waiting behind a move moved up are sorted with it.
            if !battle.herb_checks.is_empty() {
                event_actions::sort_queued(battle)?;
            }
        }
        sort = true;
        let (action, _) = actions.remove(0);
        if let Some(place) = battle.pending.iter().position(|id| *id == action.user) {
            battle.pending.remove(place);
        }
        let at = position(battle, action.user);
        battle.moment = Moment::After(at);
        // A Pokémon that has fainted doesn't act, and Showdown skips everything that
        // follows an action.
        if battle.state.pokemon(action.user).hp() == 0 {
            sort = false;
            // White Herb's checks waiting behind it run next, each an action that the
            // queue is sorted after.
            if !battle.herb_checks.is_empty() && !moved_up_to_come(&actions) {
                if event_actions::run_queued(battle)? {
                    return Ok(());
                }
                sort = true;
            }
            continue;
        }
        // The move may move up an action still to come, or add one (`prioritized.rs`).
        battle.queue = std::mem::take(&mut actions);
        if action.moved_up.is_none() || action.quashed {
            event_actions::none_queued(battle, "as the next move starts")?;
        }
        use_move::run(battle, action)?;
        actions = std::mem::take(&mut battle.queue);
        waiting_switch_in::no_drag(battle)?;
        drag::run(battle)?;
        actions = keep_pending(battle, actions);
        // Showdown clears the active move once Pokémon it forced out are dragged out.
        battle.end_action_move();
        if battle.after_action()? {
            return Ok(());
        }
        if self_switch::stop(battle, at, &actions)? {
            waiting_switch_in::through_request(battle)?;
            return Ok(());
        }
        // Counter's or Mirror Coat's own action after Encore comes first (order 5), then
        // White Herb's checks queued by the move, before 2026.6.17, each an action of its
        // own (order 99), then Focus Punch's (order 107). Neither return above can come
        // after Encore's action, which flags no one to switch out and makes no one faint,
        // so no action is lost (`Battle::charges_to_come`). A move moved up goes before
        // them all: the checks wait until it has gone (`event_actions.rs`). Encore's
        // charges can't have one to wait for, in any battle. One moved up goes in the
        // very next action, so it would have to be moved up in Encore's own action,
        // and no action both moves one up and uses Encore: Round, After You and Instruct
        // move one up each, and Encore, or Copycat or Magic Bounce using it, none. And
        // Encore moved up by After You or Instruct is the only move moved up then.
        crate::moves::encore::run_charges(battle, Charges::BeforeTurn)?;
        if !moved_up_to_come(&actions) && event_actions::run_queued(battle)? {
            return Ok(());
        }
        crate::moves::encore::run_charges(battle, Charges::PriorityCharge)?;
    }

    event_actions::none_queued(battle, "at the end of the turn")?;
    // A Pokémon revived where it fainted that waited in its slot, not active, through the
    // moves after a pass (`both_revivals.rs`) switches back in after the end of the turn,
    // as Showdown's queued `instaswitch` comes after its `residual` action.
    if !battle.inactive_in_slot.is_empty() {
        let returning = std::mem::take(&mut battle.inactive_in_slot);
        return switch_back::come_back_after_turn(battle, &returning);
    }
    let before = emergency_exit::hp_of_active(battle);
    end_of_turn::run(battle)?;
    // The end of the turn takes the mark off the slot of a Pokémon whose player passed on
    // Revival Blessing, so Showdown takes its `switchFlag` away after it, unasked.
    battle.revival_passed.clear();
    // A Red Card hit by Future Sight forces its attacker out, and Showdown drags it out
    // after the end of the turn as after any action, before anyone faints: even once a
    // later effect of the end of the turn has won the battle, as its phazing comes
    // before its check for a battle that's over.
    drag::run(battle)?;
    if battle.state.ended() {
        return Ok(());
    }
    battle.resolve_faints(true, true)?;
    if battle.state.ended() {
        return Ok(());
    }
    // Showdown marks the fainted to be replaced first, then checks for waiting effects
    // (`Update`) on those still on the field: so those knocked out at the end of the
    // turn, as by Perish Song, have fainted by then, and aren't among them.
    let fainted = battle.mark_for_replacement();
    battle.moment = Moment::End;
    battle.check_waiting()?;
    if emergency_exit::at_end(battle, &before, fainted)? {
        return Ok(());
    }
    if let Some(slots) = fainted {
        battle.state.progress = Progress::Switch(slots);
        return Ok(());
    }
    next_turn::begin(battle)
}

/// The moves still to come that are still pending, once a move may have canceled some:
/// a Pokémon dragged out loses all of its own (`drag.rs`), as Showdown's `cancelAction`
/// does, and one Gravity brings down loses the first, as its `cancelMove` does
/// (`two_turn.rs`). A Pokémon has as many moves to come as it's pending for, so the
/// first of its moves beyond that, in the queue's order, are the ones canceled.
fn keep_pending(battle: &Battle<'_>, actions: Vec<(MoveAction, i8)>) -> Vec<(MoveAction, i8)> {
    let mut kept: Vec<(MoveAction, i8)> = Vec::with_capacity(actions.len());
    for entry in actions.into_iter().rev() {
        let user = entry.0.user;
        let pending = battle.pending.iter().filter(|id| **id == user).count();
        if kept
            .iter()
            .filter(|(action, _)| action.user == user)
            .count()
            < pending
        {
            kept.push(entry);
        }
    }
    kept.reverse();
    kept
}

/// The switches in the order they'll be made, fastest first by the Speed of the Pokémon
/// leaving, as Showdown sorts its queue when choices are made. They aren't sorted again,
/// since nothing comes between them that sorts the queue. Ties are settled by the roll
/// `t3:start:switch-order`.
pub(crate) fn switch_order(
    battle: &mut Battle<'_>,
    switches: Vec<SwitchAction>,
) -> Result<Vec<SwitchAction>, StepError> {
    if switches.is_empty() {
        return Ok(switches);
    }
    let name = battle.count_moment(Question::SwitchOrder);
    let keyed = switches
        .iter()
        .map(|switch| {
            let speed = speed::action_speed(battle, switch.user)?;
            Ok(Ranked::new(
                Precedence::speed(speed),
                position(battle, switch.user),
            ))
        })
        .collect::<Result<_, StepError>>()?;
    let order = battle.speed_sort(keyed, name)?;
    Ok(order
        .into_iter()
        .map(|place| {
            *switches
                .iter()
                .find(|switch| battle.state.position(switch.user) == Some(place))
                .expect("each in the order has a switch")
        })
        .collect())
}

/// The moves still to come in the order they'll be used, as Showdown sorts its queue:
/// one another move moved up first (`prioritized.rs`), then by priority with its
/// fraction, then by Speed, and one Quash sent to the back last (`quashed.rs`), even if
/// it had been moved up.
pub(crate) fn order(
    battle: &mut Battle<'_>,
    actions: &[(MoveAction, i8)],
) -> Result<Vec<(MoveAction, i8)>, StepError> {
    let name = battle.count_moment(Question::MoveOrder);
    let mut order = Vec::new();
    let mut rest = Vec::new();
    for &queued in actions {
        if queued.0.moved_up.is_some() && !queued.0.quashed {
            order.push(queued);
        } else {
            rest.push(queued);
        }
    }
    // The rest are keyed in the order of their positions, whatever order they're kept in.
    rest.sort_by_key(|(action, _)| position(battle, action.user));
    let keyed = rest
        .iter()
        .map(|&(action, fraction)| {
            let position = position(battle, action.user);
            // Recharge has priority 0.
            let (priority, what) = match action.id {
                Chosen::Move(id) => {
                    let priority = move_priority::modified(battle, action.user, id)?;
                    (priority, Some(Effect::Move(id)))
                }
                Chosen::Recharge => (0, None),
            };
            let speed = speed::action_speed(battle, action.user)?;
            let precedence = Precedence::speed(speed)
                .order(if action.quashed { 201 } else { 200 })
                .priority(priority)
                .fraction(fraction);
            let ranked = Ranked::new(precedence, position);
            Ok(what.map_or(ranked, |what| ranked.of(what)))
        })
        .collect::<Result<_, StepError>>()?;
    let sorted = battle.speed_sort(keyed, name)?;
    // Only a moved-up action can share its user with another.
    order.extend(sorted.into_iter().map(|at| {
        *rest
            .iter()
            .find(|(action, _)| position(battle, action.user) == at)
            .expect("each in the order has a move")
    }));
    Ok(order)
}

fn position(battle: &Battle<'_>, id: PokemonId) -> Position {
    battle
        .state
        .position(id)
        .expect("everyone with a move to come is on the field")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{MoveId, Rolls, SideId, Slot, sample_battle};

    #[test]
    fn every_chosen_move_with_a_target_notes_who_is_there() {
        let state = sample_battle::holding("leftovers");
        let battle = Battle::new(&state, Rolls::likeliest(), false);
        let foe_at = Position::new(SideId::P2, Slot::B);
        let foe = battle.state.at(foe_at).unwrap();
        let action = |user_at: Position, target| {
            TurnAction::Move(MoveAction {
                user: battle.state.at(user_at).unwrap(),
                id: Chosen::Move(MoveId::new("bodyslam").unwrap()),
                target,
                mega: false,
                moved_up: None,
                quashed: false,
                original_target: None,
                picked_from: None,
                added: false,
            })
        };
        let chosen = vec![
            action(Position::new(SideId::P1, Slot::A), Some(foe_at)),
            action(Position::new(SideId::P1, Slot::B), None),
        ];
        let (actions, switches) = split_actions(&battle, chosen);
        assert!(switches.is_empty());
        let noted: Vec<_> = actions.iter().map(|a| a.original_target).collect();
        assert_eq!(noted, vec![Some(foe), None]);
    }
}
