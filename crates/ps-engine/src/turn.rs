//! Playing a turn: Showdown's `commitChoices` and `turnLoop`, for turns in which every
//! Pokémon on the field uses a move or switches out.
//!
//! Counter and Mirror Coat start their conditions first, just after the turn's first
//! event (`before_turn.rs`).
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
//! When choices are made, each move gets a fraction of priority (Stall, Quick Claw),
//! fixed for the turn. Quick Claw rolls for it then, and says so if it works, before the
//! turn's first line.
//!
//! Moves go in order of priority, then of Speed. Showdown sorts the moves still to come
//! before each one, after recording everyone's Speed again, so a Pokémon whose Speed
//! changed partway through the turn moves at its new Speed. Pokémon with the same
//! priority and Speed are tied, and the tie is settled again at each sort, by the roll
//! for that moment: `t3:start:move-order` before the first move, and
//! `t3:after-p1a:move-order` after the move, or Mega Evolution, of whoever is in `p1a`.
//! A Pokémon that has fainted doesn't move, and its skipped move isn't followed by a sort:
//! the next goes by the order already made.
//!
//! A Pokémon a move forced out, as with Roar, is dragged out once the move's action is
//! over, before anyone faints (`drag.rs`). If it hadn't moved yet, its move is canceled,
//! as is the move of a Pokémon Gravity brings down from Bounce (`two_turn.rs`).
//! A move that switches its user out, as U-turn does, stops the turn there until its
//! player chooses who comes in (`self_switch.rs`), and the turn then goes on.
//!
//! After the turn's first event, and after each switch, Mega Evolution and move, Showdown
//! checks for effects that are waiting to act (`Update`), such as Trace with nobody to
//! copy yet. Each check is a moment, counted whether or not anything acts, so that later
//! rolls are named as the harness names them. The sorting of moves when choices are made
//! is settled again before the first move, so it isn't a moment.

use crate::battle::Battle;
use crate::send_out::{self, SwitchAction};
use crate::speed::{Precedence, Ranked};
use crate::state::{Progress, TurnQueue};
use crate::turn_choice::{self, TurnAction};
use crate::use_move::{self, Chosen, MoveAction};
use crate::{
    AbilityId, Arg, Choices, Effect, EffectMoment, ItemId, LineKind, Moment, PokemonId, Position,
    Question, RollId, StepError, before_turn, drag, emergency_exit, end_of_turn, mega, moves,
    next_turn, priority_charge, self_switch, speed, switch_in,
};

/// Plays a turn, and asks for the next one's moves.
pub(crate) fn play(battle: &mut Battle<'_>, choices: &Choices) -> Result<(), StepError> {
    let chosen = turn_choice::read(battle, choices)?;
    let mut actions = Vec::new();
    let mut switches = Vec::new();
    for action in chosen {
        match action {
            TurnAction::Move(action) => actions.push(action),
            TurnAction::Switch(action) => switches.push(action),
        }
    }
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
    battle.update_speed();
    let mut fractional = Vec::new();
    for action in &actions {
        fractional.push(fractional_priority(battle, action.user)?);
    }
    let megas: Vec<PokemonId> = actions
        .iter()
        .filter(|action| action.mega)
        .map(|action| action.user)
        .collect();
    let actions: Vec<(MoveAction, i8)> = actions.into_iter().zip(fractional).collect();
    // Showdown sorts them all in one queue, switches before Mega Evolutions.
    let switches = switch_order(battle, switches)?;
    let megas = mega::order(battle, &megas)?;
    let move_actions: Vec<MoveAction> = actions.iter().map(|(action, _)| *action).collect();
    let charges = priority_charge::order(battle, &move_actions)?;
    battle.pending = actions.iter().map(|(action, _)| action.user).collect();
    battle.moment = Moment::Start;
    battle.add(LineKind::Spacer, Vec::new());
    // The turn's first event, then the check for waiting effects after it.
    battle.check_waiting()?;
    before_turn::run(battle, &move_actions)?;
    play_queue(
        battle,
        TurnQueue {
            switches,
            megas,
            charges: charges.into_iter().map(|(user, _)| user).collect(),
            moves: actions,
        },
    )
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
    } = queue;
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
        };
        if emergency_exit::after_switch_in(battle, &[(switch.target, before)], Some(rest))? {
            return Ok(());
        }
    }

    for user in megas {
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

    play_moves(battle, actions)
}

/// The rest of a turn from its moves: the moves still to come, in order, then the end of
/// the turn. A move that switches its user out, such as U-turn, stops the turn partway
/// until its player has chosen who comes in (`self_switch.rs`); the step that takes the
/// choice brings them in and comes back here with the moves left.
pub(crate) fn play_moves(
    battle: &mut Battle<'_>,
    mut actions: Vec<(MoveAction, i8)>,
) -> Result<(), StepError> {
    battle.pending = actions.iter().map(|(action, _)| action.user).collect();
    // The order left after a fainted Pokémon's move was skipped: Showdown doesn't sort
    // its queue again after an action that didn't run.
    let mut kept: Option<Vec<Position>> = None;
    loop {
        // Showdown cancels the move of a Pokémon dragged out before it moved.
        actions.retain(|(action, _)| battle.state.position(action.user).is_some());
        if actions.is_empty() {
            break;
        }
        let has_action = |at: &Position| {
            actions
                .iter()
                .any(|(action, _)| battle.state.position(action.user) == Some(*at))
        };
        let order = if let Some(left) = kept.take() {
            left.into_iter().filter(|at| has_action(at)).collect()
        } else {
            battle.update_speed();
            order(battle, &actions)?
        };
        let next = actions
            .iter()
            .position(|(action, _)| battle.state.position(action.user) == Some(order[0]))
            .expect("the first in the order has an action");
        let (action, _) = actions.remove(next);
        battle.pending.retain(|id| *id != action.user);
        battle.moment = Moment::After(position(battle, action.user));
        // A Pokémon that has fainted doesn't act, and Showdown skips everything that
        // follows an action.
        if battle.state.pokemon(action.user).hp() == 0 {
            kept = Some(order[1..].to_vec());
            continue;
        }
        use_move::run(battle, action)?;
        drag::run(battle)?;
        // A move can cancel others still to come, as Gravity does a Pokémon's in the air.
        actions.retain(|(action, _)| battle.pending.contains(&action.user));
        // Showdown clears the active move once Pokémon it forced out are dragged out.
        battle.clear_active_move();
        if battle.after_action()? || self_switch::stop(battle, &actions)? {
            return Ok(());
        }
    }

    let before = emergency_exit::hp_of_active(battle);
    end_of_turn::run(battle)?;
    if battle.state.ended() {
        return Ok(());
    }
    battle.resolve_faints(true, true);
    if battle.state.ended() {
        return Ok(());
    }
    // Showdown marks the fainted to be replaced first, though a Pokémon leaving by
    // Emergency Exit clears their marks: they're asked for once it's replaced.
    let fainted = battle.mark_for_replacement();
    if emergency_exit::at_end(battle, &before)? {
        return Ok(());
    }
    if let Some(slots) = fainted {
        battle.state.progress = Progress::Switch(slots);
        return Ok(());
    }
    next_turn::begin(battle)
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
            let speed = speed::action_speed(&battle.state, switch.user);
            Ranked::new(Precedence::speed(speed), position(battle, switch.user))
        })
        .collect();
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
/// by priority with its fraction, then by Speed.
pub(crate) fn order(
    battle: &mut Battle<'_>,
    actions: &[(MoveAction, i8)],
) -> Result<Vec<Position>, StepError> {
    let name = battle.count_moment(Question::MoveOrder);
    let keyed = actions
        .iter()
        .map(|&(action, fraction)| {
            let position = position(battle, action.user);
            // Recharge has priority 0.
            let (priority, what) = match action.id {
                Chosen::Move(id) => {
                    let data = battle.patch.moves[id.as_str()];
                    let priority = moves::priority(&battle.state, action.user, data);
                    (priority, Some(Effect::Move(id)))
                }
                Chosen::Recharge => (0, None),
            };
            let speed = speed::action_speed(&battle.state, action.user);
            let precedence = Precedence::speed(speed)
                .priority(priority)
                .fraction(fraction);
            let ranked = Ranked::new(precedence, position);
            what.map_or(ranked, |what| ranked.of(what))
        })
        .collect();
    battle.speed_sort(keyed, name)
}

/// The fraction a Pokémon's move this turn adds to its priority, in tenths, worked out
/// once when choices are made, as Showdown's `FractionalPriority` event. Stall lowers it.
/// Quick Claw can then raise it instead, on a 1 in 5 roll made for every move, which
/// says so when it works. Showdown's Quick Claw only rolls if the fraction so far is at
/// most 0, which it always is: the event starts from 0, not the move's priority.
fn fractional_priority(battle: &mut Battle<'_>, user: PokemonId) -> Result<i8, StepError> {
    let pokemon = battle.state.pokemon(user);
    let mut fraction = if pokemon.ability() == AbilityId::new("stall").expect("an ability") {
        -1
    } else {
        0
    };
    let quick_claw = ItemId::new("quickclaw").expect("an item");
    if pokemon.item() == Some(quick_claw) {
        let name = RollId {
            turn: battle.state.turn(),
            moment: Moment::Effect(EffectMoment {
                user: position(battle, user),
                effect: Effect::Item(quick_claw).name(),
                target: None,
                hit: None,
                stage: None,
            }),
            occurrence: 1,
            question: Question::Activates,
        };
        if battle.dice.chance(name, 1, 5)? {
            fraction = 1;
            let args = vec![
                Arg::Pokemon(battle.pokemon_ref(user)),
                Arg::Effect(Effect::Item(quick_claw)),
            ];
            battle.add(LineKind::Activate, args);
        }
    }
    Ok(fraction)
}

fn position(battle: &Battle<'_>, id: PokemonId) -> Position {
    battle
        .state
        .position(id)
        .expect("everyone with a move to come is on the field")
}
