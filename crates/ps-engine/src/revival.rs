//! The step after Revival Blessing: its player's choice of which fainted Pokémon to
//! revive, the revival, and the rest of the turn. Showdown's `revivalblessing` action.
//!
//! Showdown asks with a switch request for the user's slot (`self_switch.rs`), and reads
//! the answer as a switch, slot by slot as in any switch request (`replacements.rs`), so
//! the user's partner's slot is passed over. The choice has to name a Pokémon of the
//! side's that has fainted; one that hasn't is refused as invalid. `default` picks the
//! first that has fainted, in the lineup's order.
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
//! Not supported: reviving a Pokémon on the field with no move left in the turn, when
//! Showdown's queued switch would come after the end of the turn, and passing, which
//! Showdown accepts only when the side has no one else to bring in.

use std::borrow::Cow;

use crate::battle::Battle;
use crate::conditions::At;
use crate::send_out;
use crate::state::RestOfTurn;
use crate::{
    Arg, Choices, Effect, LineKind, Moment, PokemonId, Position, Question, SideChoice, SlotChoice,
    StepError, Tag, self_switch, switch_in, turn,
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
    battle.update_speed();
    battle.moment = Moment::After(rest.after);
    battle.add(LineKind::Spacer, Vec::new());
    battle.state.pokemon_mut(revived).clear_fainted_status();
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
        Arg::Tag(
            Tag::From,
            Some(Box::new(Arg::Effect(Effect::Move(
                self_switch::revival_blessing(),
            )))),
        ),
    ];
    battle.add_with_hp(revived, LineKind::Heal, args);
    // Showdown takes the mark off its user's slot once the Pokémon is revived.
    battle.remove_condition(At::Slot(rest.after, "revivalblessing"));
    if battle.after_action()? {
        return Ok(());
    }
    if let Some(position) = battle.state.position(revived) {
        come_back(battle, &rest, revived, position)?;
        if battle.state.ended() {
            return Ok(());
        }
    }
    turn::play_moves(battle, rest.queue.moves)
}

/// Switches a Pokémon revived where it fainted back in, as Showdown's queued
/// `instaswitch` for it. The queue is sorted first, as before any move, though the
/// switch goes first whatever the order.
fn come_back(
    battle: &mut Battle<'_>,
    rest: &RestOfTurn,
    revived: PokemonId,
    position: Position,
) -> Result<(), StepError> {
    // Showdown sorts only when a move is next. Without one, the switch would come after
    // the end of the turn.
    if rest.queue.moves.is_empty() {
        return Err(StepError::Unported(Cow::Borrowed(
            "Revival Blessing on a Pokémon still on the field, as the turn's last move",
        )));
    }
    battle.update_speed();
    battle.count_moment(Question::SwitchOrder);
    turn::order(battle, &rest.queue.moves)?;
    battle.moment = Moment::After(position);
    // Pursuit's chance, then the check for waiting effects after it.
    battle.check_waiting()?;
    battle.leave_field(revived);
    send_out::come_in(battle, revived, send_out::Entry::Switch);
    if battle.after_action()? {
        return Ok(());
    }
    switch_in::run(battle, &[revived])?;
    battle.resolve_faints(true, true);
    Ok(())
}

/// The Pokémon the side chose to revive.
fn read(
    battle: &Battle<'_>,
    rest: &RestOfTurn,
    choice: Option<&SideChoice>,
) -> Result<PokemonId, StepError> {
    let side = rest.after.side;
    let invalid = |why: &str| StepError::InvalidChoice(format!("{side}: {why}"));
    let Some(SideChoice::Slots(list)) = choice else {
        return Err(invalid("it has to choose a fainted Pokémon to revive"));
    };
    // Choices for slots that aren't asked anything are passed over.
    let [slot] = list.as_slice() else {
        return Err(invalid("it has to choose one fainted Pokémon to revive"));
    };
    let lineup = battle.state.side(side).lineup();
    let fainted = |place: usize| {
        battle.fainted(PokemonId {
            side,
            index: lineup[place],
        })
    };
    let place = match *slot {
        SlotChoice::Default => (0..lineup.len())
            .find(|&place| fainted(place))
            .expect("Revival Blessing fails unless someone has fainted (its `try_hit`)"),
        SlotChoice::Switch(place) => {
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
        SlotChoice::Pass if battle.can_bring_in(side) => {
            return Err(invalid("it has to choose a fainted Pokémon to revive"));
        }
        SlotChoice::Pass => {
            return Err(StepError::Unported(Cow::Borrowed(
                "passing on Revival Blessing",
            )));
        }
        SlotChoice::Move { .. } => {
            return Err(invalid(
                "it has to choose a fainted Pokémon to revive, not a move",
            ));
        }
    };
    Ok(PokemonId {
        side,
        index: lineup[place],
    })
}
