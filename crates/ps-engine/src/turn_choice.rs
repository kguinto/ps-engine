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
//! In doubles, it leaves a move that needs a target without one, and Showdown aims it at
//! random: the roll `t1:p1a:bodyslam:target`, made as the move is used (`targets.rs`),
//! except for a move aimed at a partner, which can only be aimed at the one there.
//!
//! A move is checked against the options the request shows (`options.rs`, with what
//! refused choices have shown since, `reveal.rs`), not worked out again here: the moves
//! listed and how each is aimed, what the Pokémon is locked into, and whether it can Mega
//! Evolve. A locked Pokémon, which has to recharge (`recharge.rs`) or strike with a
//! two-turn move (`two_turn.rs`), can choose only that, as its first move with no target;
//! a two-turn move strikes where it was aimed as it charged. A Pokémon offered only
//! Struggle can choose only it the same way.
//!
//! Two things come from the battle itself, as in Showdown, because the request can hide
//! them from the last Pokémon on its side's field. A move disabled out of sight looks
//! usable, but is refused. A Pokémon whose moves are all disabled, though some are hidden
//! from its player, chooses a move as usual, and uses Struggle whichever it chose
//! (`moves/struggle.rs`). A disabled move is refused as unavailable when the refusal
//! shows the player something new, and as invalid when it doesn't, as Showdown names them
//! (`reveal.rs`).
//!
//! A move can be chosen with Mega Evolution (`mega.rs`). It's refused as invalid if the
//! Pokémon isn't offered it, or if another Pokémon on its side chose to in the same
//! choice. Showdown checks those last, after the move itself, and takes a locked
//! Pokémon's or Struggle's choice before them, leaving the Mega Evolution out.
//!
//! A switch is refused as invalid if there's no Pokémon in that place, it's already on
//! the field, it has fainted, or the side's other slot chose it too. Then, if the Pokémon
//! switching out is trapped (`options.rs`), it's refused as unavailable or invalid, by
//! whether the refusal shows its player something new (`reveal.rs`).

use crate::battle::Battle;
use crate::moves;
use crate::options;
use crate::pokemon::{MoveSlot, Trapping};
use crate::reveal;
use crate::send_out::SwitchAction;
use crate::two_turn;
use crate::use_move::{Chosen, MoveAction};
use crate::{
    Choices, GameType, Locked, MoveTarget, PokemonId, Position, SideChoice, SideId, SlotChoice,
    StepError,
};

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
    if battle.state.pokemon(user).trapped != Trapping::No {
        let why = format!("{position}: it's trapped");
        return Err(reveal::refuse_trapped(&battle.state, position, why));
    }
    Ok(())
}

/// A Pokémon's choice of a move, checked against the options its request shows
/// (`options.rs`, with what refused choices have shown since), in the order Showdown's
/// `chooseMove` checks them.
fn read_slot(
    battle: &Battle<'_>,
    position: Position,
    choice: SlotChoice,
) -> Result<MoveAction, StepError> {
    let user = battle.state.at(position).expect("it's on the field");
    let pokemon = battle.state.pokemon(user);
    let options = options::offered(&battle.state, position, user);
    let invalid = |why: String| StepError::InvalidChoice(format!("{position}: {why}"));
    if let Some(locked) = options.locked {
        let (id, target) = match locked {
            Locked::Recharge => (Chosen::Recharge, None),
            // It strikes where it was aimed as it charged.
            Locked::Move(id) => (Chosen::Move(id), two_turn::aimed_at(pokemon)),
        };
        return read_locked(position, user, id, target, choice);
    }
    // Whether it really has a move it can use, whatever the request shows: Showdown's
    // `getMoves`. With none, the move chosen from the request is Struggle.
    let any_usable = pokemon.moves().iter().any(MoveSlot::usable);
    // In singles, a move that would need a target in doubles can be left without one.
    let doubles = battle.state.game_type() == GameType::Doubles;
    let (index, target, mega) = match choice {
        SlotChoice::Move {
            index,
            target,
            mega,
        } => (usize::from(index), target, mega),
        SlotChoice::Default => {
            // The first move offered that isn't shown as disabled and isn't disabled out
            // of sight. With every move disabled out of sight, there's none, and it's
            // Struggle.
            let first = options.moves.iter().enumerate().position(|(i, option)| {
                !option.disabled
                    && pokemon
                        .moves()
                        .get(i)
                        .is_none_or(|slot| slot.id != option.id || slot.usable())
            });
            let Some(first) = first else {
                return Ok(struggle(user));
            };
            let kind = options.moves[first].target;
            (first, automatic_target(battle, position, user, kind), false)
        }
        SlotChoice::Switch(_) => unreachable!("switches are read by `read_switch`"),
        SlotChoice::Pass => {
            return Err(invalid("it can't pass while it can act".to_owned()));
        }
    };
    let Some(option) = options.moves.get(index) else {
        return Err(invalid(format!(
            "{} doesn't have a move {}",
            pokemon.name(),
            index + 1
        )));
    };
    let id = option.id;
    let needs = option.target.filter(|kind| moves::needs_target(*kind));
    let target = match (target, needs) {
        (None, Some(_)) if doubles && !matches!(choice, SlotChoice::Default) => {
            return Err(invalid(format!("{id} needs a target")));
        }
        (Some(_), None) => {
            return Err(invalid(format!("{id} can't be given a target")));
        }
        (Some(target), Some(kind))
            if !battle.state.slots().contains(&target.slot)
                || !moves::valid_target(kind, position, target) =>
        {
            return Err(invalid(format!("{target} isn't a target for {id}")));
        }
        (target, _) => moves::curse::chosen_target(id, option.target, position, target),
    };
    // A Pokémon offered only Struggle, or whose moves are all disabled out of sight, uses
    // Struggle whatever it chose, with no Mega Evolution.
    if !any_usable {
        return Ok(struggle(user));
    }
    // With a move it can use, the request lists its own moves. A move disabled out of
    // sight looks usable, but is refused too: Showdown checks the move itself.
    if option.disabled || pokemon.moves()[index].disabled {
        let why = format!("{position}: {id} is disabled");
        return Err(reveal::refuse_disabled(&battle.state, position, id, why));
    }
    if mega && !options.can_mega {
        return Err(invalid(format!("{} can't Mega Evolve", pokemon.name())));
    }
    Ok(MoveAction {
        user,
        id: Chosen::Move(id),
        target,
        mega,
        moved_up: None,
        quashed: false,
        original_target: None,
    })
}

/// Where Showdown's automatic choice aims a move in doubles, as its `resolveAction` aims a
/// move chosen without a target: as the choice is made, with `getRandomTarget`. By the
/// move's target:
///
/// - `AdjacentAlly`, such as Helping Hand: at the partner, if it hasn't fainted, the only
///   one Showdown can pick. It's aimed now, as Showdown's target stays on the partner
///   even if the partner faints before the move is used. With the partner already
///   fainted, Showdown picks nobody: this gives `None`, and `random_target` finds nobody
///   as the move is used, so it fails with no target.
/// - `Normal`, `Any` and `AdjacentFoe`: left without a target here, and aimed at a foe at
///   random as the move is used (`targets.rs`). That gives Showdown's result and the name
///   the harness gives its pick: Showdown aims again as the move is used if the foe it
///   picked has fainted, and the foes left then are among those it picked from, in the
///   same positions.
/// - `AdjacentAllyOrSelf`, such as Acupressure: left without a target here, and aimed at
///   its user as the move is used, as Showdown aims it, with no roll.
fn automatic_target(
    battle: &Battle<'_>,
    position: Position,
    user: PokemonId,
    kind: Option<MoveTarget>,
) -> Option<Position> {
    if battle.state.game_type() != GameType::Doubles || kind != Some(MoveTarget::AdjacentAlly) {
        return None;
    }
    battle
        .state
        .active()
        .into_iter()
        .find(|&(at, id)| {
            at.side == position.side && id != user && battle.state.pokemon(id).hp() > 0
        })
        .map(|(at, _)| at)
}

/// Using Struggle, which Showdown's `chooseMove` chooses directly when no move can be,
/// not through an event.
fn struggle(user: PokemonId) -> MoveAction {
    MoveAction {
        user,
        id: Chosen::Move(moves::struggle::id()),
        target: None,
        mega: false,
        moved_up: None,
        quashed: false,
        original_target: None,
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
            moved_up: None,
            quashed: false,
            original_target: None,
        }),
        SlotChoice::Switch(_) => unreachable!("switches are read by `read_switch`"),
        SlotChoice::Pass => Err(invalid("it can't pass while it can act".to_owned())),
    }
}
