//! Reading each side's choices for a turn into the moves to be used and the switches to
//! be made, as Showdown's `chooseMove` and `chooseSwitch` check them.
//!
//! Choices are read slot by slot from the left, one for each Pokémon on the field. A
//! slot whose Pokémon has fainted can be left out, and is passed over, or be passed
//! explicitly; a Pokémon that can act can't be passed.
//!
//! Each Pokémon on the field chooses a move by its place in the request, and a target
//! for a move that needs one in doubles, or a Pokémon to switch to by its place in the
//! side's lineup. In singles a target can be given or left out, as Showdown asks for one
//! only when a side has two places on the field. A side can also leave every choice to
//! Showdown's automatic choice, which takes each Pokémon's first move that it can use.
//! An automatic choice in doubles of a move that needs a target, which Showdown aims at
//! random, isn't supported yet.
//!
//! A Pokémon offered only Struggle can choose only it, as its first move with no target.
//! One whose moves are all disabled, though some are hidden from its player, chooses a
//! move as usual, and uses Struggle whichever it chose (`moves/struggle.rs`).
//!
//! A move can be chosen with Mega Evolution (`mega.rs`). It's refused as invalid if the
//! Pokémon can't Mega Evolve, or if another Pokémon on its side chose to in the same
//! choice. Showdown checks those last, after the move itself.
//!
//! A Pokémon that has to recharge can only choose Recharge, as its first move
//! (`recharge.rs`), and one striking with a two-turn move only that move, aimed where it
//! was aimed as it charged (`two_turn.rs`).
//!
//! A switch is refused as invalid if there's no Pokémon in that place, it's already on
//! the field, it has fainted, or the side's other slot chose it too. Then, if the Pokémon
//! switching out is trapped (`trapping.rs`), it's refused as unavailable or invalid, by
//! whether the refusal shows its player something new (`reveal.rs`).
//!
//! A disabled move is refused as unavailable when the refusal shows the player something
//! new, and as invalid when it doesn't, as Showdown names them (`reveal.rs`). Whether it's
//! disabled is the truth, not what the request shows: a move hidden from the last
//! Pokémon on the field is refused too.

use std::borrow::Cow;

use crate::ask;
use crate::battle::Battle;
use crate::moves;
use crate::pokemon::Trapped;
use crate::recharge;
use crate::reveal;
use crate::send_out::SwitchAction;
use crate::two_turn;
use crate::use_move::{Chosen, MoveAction};
use crate::{Choices, GameType, PokemonId, Position, SideChoice, SideId, SlotChoice, StepError};

/// What a Pokémon on the field chose to do this turn.
#[derive(Clone, Copy, Debug)]
pub(crate) enum TurnAction {
    Move(MoveAction),
    Switch(SwitchAction),
}

/// What both sides chose, player 1's first, each side's from its left.
pub(crate) fn read(battle: &Battle<'_>, choices: &Choices) -> Result<Vec<TurnAction>, StepError> {
    let mut actions = Vec::new();
    for side in SideId::ALL {
        actions.extend(read_side(battle, side, choices.side(side))?);
    }
    Ok(actions)
}

fn read_side(
    battle: &Battle<'_>,
    side: SideId,
    choice: Option<&SideChoice>,
) -> Result<Vec<TurnAction>, StepError> {
    let invalid = |why: String| StepError::InvalidChoice(format!("{side}: {why}"));
    let slots = match choice {
        Some(SideChoice::Slots(slots)) => slots,
        Some(SideChoice::Team(_)) => {
            return Err(invalid(
                "it can only choose a team at team preview".to_owned(),
            ));
        }
        None => return Err(invalid("it has to choose what its Pokémon do".to_owned())),
    };
    let active = battle.state.game_type().active_per_side();
    if slots.len() > active {
        return Err(invalid(format!(
            "it chose for {} Pokémon, but has {active} slots",
            slots.len()
        )));
    }
    // Showdown reads the choices slot by slot from the left. A slot whose Pokémon has
    // fainted is passed over without being named, but can be passed explicitly.
    let can_act = |index: usize| {
        let position = Position::new(side, battle.state.slots()[index]);
        battle
            .state
            .at(position)
            .filter(|id| battle.state.pokemon(*id).hp() > 0)
            .map(|_| position)
    };
    let skip_fainted = |index: &mut usize| {
        while *index < active && can_act(*index).is_none() {
            *index += 1;
        }
    };
    let mut index = 0;
    let mut switching_in = Vec::new();
    let mut actions = Vec::new();
    let mut read = |slot: SlotChoice, index: &mut usize| -> Result<(), StepError> {
        if slot == SlotChoice::Pass {
            if *index >= active {
                return Err(invalid("it chose for more Pokémon than it has".to_owned()));
            }
            if let Some(position) = can_act(*index) {
                return Err(StepError::InvalidChoice(format!(
                    "{position}: it can't pass while it can act"
                )));
            }
            *index += 1;
            return Ok(());
        }
        skip_fainted(index);
        let Some(position) = (*index < active).then(|| can_act(*index)).flatten() else {
            return Err(invalid(
                "it chose for more Pokémon than it has that can act".to_owned(),
            ));
        };
        let action = match slot {
            SlotChoice::Switch(place) => {
                let target = read_switch(battle, position, place, &switching_in)?;
                refuse_if_trapped(battle, position)?;
                switching_in.push(place);
                TurnAction::Switch(SwitchAction {
                    user: battle.state.at(position).expect("it's on the field"),
                    target,
                })
            }
            _ => TurnAction::Move(read_slot(battle, position, slot)?),
        };
        let megas = |done: &TurnAction| matches!(done, TurnAction::Move(chosen) if chosen.mega);
        if megas(&action) && actions.iter().any(megas) {
            return Err(StepError::InvalidChoice(format!(
                "{position}: only one Pokémon on a side can Mega Evolve"
            )));
        }
        actions.push(action);
        *index += 1;
        Ok(())
    };
    for &slot in slots {
        if slots[..] == [SlotChoice::Default] {
            // A side's automatic choice alone, as Showdown's `default`, fills every slot.
            loop {
                skip_fainted(&mut index);
                if index >= active {
                    break;
                }
                read(SlotChoice::Default, &mut index)?;
            }
        } else {
            read(slot, &mut index)?;
        }
    }
    skip_fainted(&mut index);
    if index < active {
        return Err(invalid(
            "it has to choose for each of its Pokémon that can act".to_owned(),
        ));
    }
    Ok(actions)
}

/// The Pokémon a slot chose to switch to, by its place in the side's lineup.
pub(crate) fn read_switch(
    battle: &Battle<'_>,
    position: Position,
    place: u8,
    switching_in: &[u8],
) -> Result<PokemonId, StepError> {
    let invalid = |why: String| StepError::InvalidChoice(format!("{position}: {why}"));
    let lineup = battle.state.side(position.side).lineup();
    let Some(&index) = lineup.get(usize::from(place)) else {
        return Err(invalid(format!(
            "there's no Pokémon in place {} to switch to",
            place + 1
        )));
    };
    if usize::from(place) < battle.state.game_type().active_per_side() {
        return Err(invalid(
            "it can't switch to a Pokémon on the field".to_owned(),
        ));
    }
    if switching_in.contains(&place) {
        return Err(invalid(format!(
            "the Pokémon in place {} can only switch in once",
            place + 1
        )));
    }
    let target = PokemonId {
        side: position.side,
        index,
    };
    if battle.state.pokemon(target).hp() == 0 {
        return Err(invalid("it can't switch to a fainted Pokémon".to_owned()));
    }
    Ok(target)
}

/// Refuses a switch out of a position whose Pokémon is trapped. Only a switch chosen for
/// a turn can be: replacing a Pokémon that fainted never is, as in Showdown.
fn refuse_if_trapped(battle: &Battle<'_>, position: Position) -> Result<(), StepError> {
    let user = battle.state.at(position).expect("it's on the field");
    if battle.state.pokemon(user).trapped != Trapped::No {
        let why = format!("{position}: it's trapped");
        return Err(reveal::refuse_trapped(&battle.state, position, why));
    }
    Ok(())
}

fn read_slot(
    battle: &Battle<'_>,
    position: Position,
    choice: SlotChoice,
) -> Result<MoveAction, StepError> {
    let user = battle.state.at(position).expect("it's on the field");
    let pokemon = battle.state.pokemon(user);
    let invalid = |why: String| StepError::InvalidChoice(format!("{position}: {why}"));
    // In singles, a move that would need a target in doubles can be left without one.
    let doubles = battle.state.game_type() == GameType::Doubles;
    if recharge::must(pokemon) {
        return read_locked(position, user, Chosen::Recharge, None, choice);
    }
    if let Some((id, target)) = two_turn::locked(pokemon) {
        return read_locked(position, user, Chosen::Move(id), target, choice);
    }
    let usable = |index: usize| {
        pokemon
            .moves()
            .get(index)
            .is_some_and(|slot| !slot.disabled && slot.pp > 0)
    };
    let struggle = struggle(user);
    if ask::offers_only_struggle(&battle.state, position, user) {
        return read_struggle(battle, position, user, choice);
    }
    // With every move disabled out of sight, whatever move it chooses is Struggle, once
    // the choice has been checked against the moves it was shown, as Showdown's
    // `chooseMove` does, with no Mega Evolution.
    let none_usable = !(0..pokemon.moves().len()).any(usable);
    if none_usable && choice == SlotChoice::Default {
        return Ok(struggle);
    }
    let (index, target, mega) = match choice {
        SlotChoice::Move {
            index,
            target,
            mega,
        } => (usize::from(index), target, mega),
        SlotChoice::Default => {
            let first = (0..pokemon.moves().len())
                .find(|&i| usable(i))
                .expect("there is one");
            let id = pokemon.moves()[first].id;
            if doubles && moves::needs_target(moves::target_type(battle.patch, pokemon, id)) {
                return Err(StepError::Unported(Cow::Borrowed(
                    "a move aimed at random by an automatic choice",
                )));
            }
            (first, None, false)
        }
        SlotChoice::Switch(_) => unreachable!("switches are read by `read_switch`"),
        SlotChoice::Pass => {
            return Err(invalid("it can't pass while it can act".to_owned()));
        }
    };
    let Some(slot) = pokemon.moves().get(index) else {
        return Err(invalid(format!(
            "{} doesn't have a move {}",
            pokemon.name(),
            index + 1
        )));
    };
    let kind = moves::target_type(battle.patch, pokemon, slot.id);
    let target = match target {
        None if doubles && moves::needs_target(kind) => {
            return Err(invalid(format!("{} needs a target", slot.id)));
        }
        Some(_) if !moves::needs_target(kind) => {
            return Err(invalid(format!("{} can't be given a target", slot.id)));
        }
        Some(target)
            if !battle.state.slots().contains(&target.slot)
                || !moves::valid_target(kind, position, target) =>
        {
            return Err(invalid(format!("{target} isn't a target for {}", slot.id)));
        }
        target => target,
    };
    if none_usable {
        return Ok(struggle);
    }
    if !usable(index) {
        let why = format!("{position}: {} is disabled", slot.id);
        return Err(reveal::refuse_disabled(
            &battle.state,
            position,
            slot.id,
            why,
        ));
    }
    if mega && pokemon.can_mega_evolve().is_none() {
        return Err(invalid(format!("{} can't Mega Evolve", pokemon.name())));
    }
    Ok(MoveAction {
        user,
        id: Chosen::Move(slot.id),
        target,
        mega,
    })
}

/// Using Struggle.
fn struggle(user: PokemonId) -> MoveAction {
    MoveAction {
        user,
        id: Chosen::Move(moves::struggle::id()),
        target: None,
        mega: false,
    }
}

/// The choice of a Pokémon offered only Struggle, as its first move with no target.
/// Showdown takes it before looking at Mega Evolution, so a choice to Mega Evolve too is
/// taken, and the Mega Evolution left out.
fn read_struggle(
    battle: &Battle<'_>,
    position: Position,
    user: PokemonId,
    choice: SlotChoice,
) -> Result<MoveAction, StepError> {
    let invalid = |why: String| StepError::InvalidChoice(format!("{position}: {why}"));
    match choice {
        SlotChoice::Move { index, .. } if index > 0 => Err(invalid(format!(
            "{} doesn't have a move {}",
            battle.state.pokemon(user).name(),
            index + 1
        ))),
        SlotChoice::Move {
            target: Some(_), ..
        } => Err(invalid("struggle can't be given a target".to_owned())),
        SlotChoice::Move { .. } | SlotChoice::Default => Ok(struggle(user)),
        SlotChoice::Switch(_) => unreachable!("switches are read by `read_switch`"),
        SlotChoice::Pass => Err(invalid("it can't pass while it can act".to_owned())),
    }
}

/// The choice of a Pokémon that's locked into recharging or a two-turn move's strike,
/// whose only option is its first move with no target, aimed at `target`. Showdown takes
/// it before looking at Mega Evolution, so a choice to Mega Evolve too is taken, and the
/// Mega Evolution left out.
fn read_locked(
    position: Position,
    user: PokemonId,
    id: Chosen,
    target: Option<Position>,
    choice: SlotChoice,
) -> Result<MoveAction, StepError> {
    let invalid = |why: String| StepError::InvalidChoice(format!("{position}: {why}"));
    match choice {
        SlotChoice::Move { index, .. } if index > 0 => Err(invalid(format!(
            "it's locked, so it doesn't have a move {}",
            index + 1
        ))),
        SlotChoice::Move {
            target: Some(_), ..
        } => Err(invalid("a locked move can't be given a target".to_owned())),
        SlotChoice::Move { .. } | SlotChoice::Default => Ok(MoveAction {
            user,
            id,
            target,
            mega: false,
        }),
        SlotChoice::Switch(_) => unreachable!("switches are read by `read_switch`"),
        SlotChoice::Pass => Err(invalid("it can't pass while it can act".to_owned())),
    }
}
