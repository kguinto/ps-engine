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
//! Not supported: passing, which Showdown accepts only when the side has no one else to
//! bring in.

use std::borrow::Cow;

use crate::battle::Battle;
use crate::conditions::At;
use crate::send_out;
use crate::state::{Progress, RestOfTurn};
use crate::{
    Arg, Choices, Effect, LineKind, Moment, PokemonId, Position, Question, SideChoice, SideId,
    SlotChoice, StepError, end_of_turn, next_turn, self_switch, switch_in, turn,
};

/// Whether the turn is waiting for whom to revive with Revival Blessing.
pub(crate) fn waiting(battle: &Battle<'_>) -> bool {
    battle.state.reviving().is_some()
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
    let revived = read(battle, &rest, choices.side(side))?;
    battle.state.rest_of_turn = None;
    battle.update_speed()?;
    battle.moment = Moment::After(rest.after);
    battle.add(LineKind::Spacer, Vec::new());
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
    battle.remove_condition(At::Slot(rest.after, "revivalblessing"));
    if battle.after_action()? {
        return Ok(());
    }
    if let Some(position) = battle.state.position(revived) {
        if rest.queue.moves.is_empty() {
            return come_back_after_turn(battle, revived, position);
        }
        come_back(battle, &rest, revived, position)?;
        if battle.state.ended() {
            return Ok(());
        }
    }
    turn::play_moves(battle, rest.queue.moves)
}

/// Switches a Pokémon revived where it fainted back in, as Showdown's queued
/// `instaswitch` for it, with moves still to come. The queue is sorted first, as before
/// any move, though the switch goes first whatever the order.
fn come_back(
    battle: &mut Battle<'_>,
    rest: &RestOfTurn,
    revived: PokemonId,
    position: Position,
) -> Result<(), StepError> {
    battle.update_speed()?;
    battle.count_moment(Question::SwitchOrder);
    turn::order(battle, &rest.queue.moves)?;
    switch_back(battle, revived, position)
}

/// Plays the end of the turn, then switches a Pokémon revived where it fainted back in,
/// when no move is left in the turn. Showdown's `addChoice` puts the `instaswitch` at the
/// end of its queue, after the turn's `residual` action, and nothing sorts the queue,
/// which Showdown does only before a move. The end of the turn runs with the Pokémon
/// still in its slot, but not active (`Battle::inactive_in_slot`). Showdown resolves
/// faints after it, with a check for a win, as after any end of the turn, so a Pokémon
/// that Perish Song's end knocks out faints before the switch, and a win ends the battle
/// before it. A battle won there ends with the revived Pokémon in its slot, which
/// Showdown counts as off the field and the saved state can't yet tell from being on it
/// (#540). Since an `instaswitch` comes next, Showdown checks for neither waiting effects
/// nor Emergency Exit after the end of the turn.
fn come_back_after_turn(
    battle: &mut Battle<'_>,
    revived: PokemonId,
    position: Position,
) -> Result<(), StepError> {
    battle.inactive_in_slot = Some(revived);
    let ended = end_of_turn::run(battle);
    battle.inactive_in_slot = None;
    ended?;
    if battle.state.ended() {
        return Ok(());
    }
    battle.resolve_faints(true, true)?;
    if battle.state.ended() {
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
/// request in which only the user's slot is asked.
///
/// The choices are read slot by slot from the left. A switch, or `default`, passes over
/// the slots that aren't asked to reach the user's, so `switch 3` alone answers for
/// either slot, and `switch 3, pass` from the left or `pass, switch 3` from the right
/// name the other slot too. Once the user's slot is answered, only `pass` can follow, for
/// a slot after it. `default` answers for every slot left, so it ends the list: anything
/// after it is refused. The user's slot can pass only when the side has no one on the
/// bench to bring in, as in any switch request.
fn read(
    battle: &Battle<'_>,
    rest: &RestOfTurn,
    choice: Option<&SideChoice>,
) -> Result<PokemonId, StepError> {
    let side = rest.after.side;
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
        .position(|&slot| slot == rest.after.slot)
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
        Some(id) => Ok(id),
        // Reachable, as when everyone the side has left is on the field, but not ported.
        // Showdown's `choosePass` takes it as a `pass` action, which does nothing: the
        // user keeps its `switchFlag` and its slot the `revivalblessing` condition, whose
        // `duration` nothing counts down, so `runAction` asks again after every action
        // that follows, the end of the turn included, until the side revives someone or
        // the user faints (`sim/side.ts`, `sim/battle.ts`). The engine would have to keep
        // the revival waiting across actions and turns, in its saved state.
        None if passed => Err(StepError::Unported(Cow::Borrowed(
            "passing on Revival Blessing",
        ))),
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
