//! Reading a side's choice of whom to revive with Revival Blessing, as Showdown's
//! `choose` reads a switch request in which only the user's slot is asked.
//!
//! Showdown asks with a switch request for the user's slot (`self_switch.rs`), and reads
//! the answer as a switch, slot by slot as in any switch request (`replacement_choice.rs`):
//! a switch passes over the partner's slot, which isn't asked, and the partner's slot may
//! also be named with `pass` in its place, as in `switch 3, pass` from the left slot.
//! After the user's slot only `pass` can follow; anything else there is one choice too
//! many. The choice has to name a Pokémon of the side's that has fainted; one that hasn't
//! is refused as invalid. `default` picks the first that has fainted, in the lineup's
//! order. The user's slot can pass only when the side has no one on the bench to bring
//! in, as in any switch request.
//!
//! The choice is read the same way when asked alone (`revival.rs`), together with the
//! other side's switches (`replacements.rs`), or with the foe's own revival
//! (`both_revivals.rs`).

use crate::battle::Battle;
use crate::{PokemonId, Position, SideChoice, SideId, SlotChoice, StepError};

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
