//! Reading each side's choices for a turn into the moves to be used, as Showdown's
//! `chooseMove` checks them.
//!
//! Each Pokémon on the field chooses a move by its place in the request, and a target
//! for a move that needs one in doubles. In singles a target can be given or left out,
//! as Showdown asks for one only when a side has two places on the field. A side can
//! also leave every choice to Showdown's automatic choice, which takes each Pokémon's
//! first move that it can use. Switching, Mega Evolution and Struggle aren't supported
//! yet, nor an automatic choice in doubles of a move that needs a target, which
//! Showdown aims at random.

use std::borrow::Cow;

use crate::battle::Battle;
use crate::moves;
use crate::use_move::MoveAction;
use crate::{Choices, GameType, Position, SideChoice, SideId, SlotChoice, StepError};

/// The moves both sides chose, player 1's first, each side's from its left.
pub(crate) fn read(battle: &Battle<'_>, choices: &Choices) -> Result<Vec<MoveAction>, StepError> {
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
) -> Result<Vec<MoveAction>, StepError> {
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
    let positions: Vec<Position> = battle
        .state
        .slots()
        .iter()
        .map(|slot| Position::new(side, *slot))
        .filter(|position| {
            battle
                .state
                .at(*position)
                .is_some_and(|id| battle.state.pokemon(id).hp() > 0)
        })
        .collect();
    let all_default = slots[..] == [SlotChoice::Default];
    if !all_default && slots.len() != positions.len() {
        return Err(invalid(format!(
            "it chose for {} Pokémon, but has {} on the field",
            slots.len(),
            positions.len()
        )));
    }
    positions
        .iter()
        .enumerate()
        .map(|(i, position)| {
            let slot = if all_default {
                SlotChoice::Default
            } else {
                slots[i]
            };
            read_slot(battle, *position, slot)
        })
        .collect()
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
    let usable = |index: usize| {
        pokemon
            .moves()
            .get(index)
            .is_some_and(|slot| !slot.disabled && slot.pp > 0)
    };
    if !(0..pokemon.moves().len()).any(usable) {
        return Err(StepError::Unported(Cow::Borrowed("Struggle")));
    }
    let (index, target) = match choice {
        SlotChoice::Move { mega: true, .. } => {
            return Err(StepError::Unported(Cow::Borrowed("Mega Evolution")));
        }
        SlotChoice::Move { index, target, .. } => (usize::from(index), target),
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
            (first, None)
        }
        SlotChoice::Switch(_) => return Err(StepError::Unported(Cow::Borrowed("switching"))),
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
    if !usable(index) {
        return Err(StepError::UnavailableChoice(format!(
            "{position}: {} is disabled",
            slot.id
        )));
    }
    Ok(MoveAction {
        user,
        id: slot.id,
        target,
    })
}
