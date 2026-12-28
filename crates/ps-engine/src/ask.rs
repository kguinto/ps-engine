//! What each player is asked, built from the battle's state, as Showdown's
//! `getRequests` does. Nothing here changes the state or rolls.
//!
//! Each Pokémon on the field is shown its options, which are worked out in one place
//! (`options.rs`), so that a turn's choices can be checked against the same options
//! (`turn_choice.rs`). This builds the rest of the request around them: what's asked at
//! each point in the battle, and each side as its own player sees it.
//!
//! A Pokémon that used Revival Blessing is shown as `reviving` while its slot keeps the
//! move's mark, and one inside its partner's mouth through Commander as `commanding`
//! (`conditions/commanding.rs`).

use crate::conditions::{RevivalBlessing, commanding};
use crate::state::Progress;
use crate::{
    BattleState, PokemonId, PokemonInfo, Position, Request, Requests, SideId, SideInfo, options,
};

/// Each side's request.
///
/// # Panics
///
/// If the battle hasn't started, when there's nothing to ask.
pub(crate) fn requests(state: &BattleState) -> Requests {
    let request = |side: SideId| match state.progress {
        Progress::NotStarted | Progress::Ended(_) => {
            unreachable!("nothing is asked before the battle starts or once it's over")
        }
        Progress::Switch(slots) => {
            let slots = slots[side.index()];
            if slots.contains(&true) {
                Request::Switch {
                    slots: slots[..state.active_per_side()].to_vec(),
                    side: side_info(state, side),
                }
            } else {
                Request::Wait {
                    side: side_info(state, side),
                }
            }
        }
        Progress::TeamPreview => Request::TeamPreview {
            bring: state.game_type().bring(),
            side: side_info(state, side),
        },
        Progress::Move => Request::Move {
            active: state
                .slots()
                .iter()
                .map(|slot| Position::new(side, *slot))
                .filter_map(|position| Some((position, state.at(position)?)))
                .map(|(position, id)| options::offered(state, position, id))
                .collect(),
            side: side_info(state, side),
            updated: state.side(side).revealed.updated,
        },
    };
    Requests {
        p1: request(SideId::P1),
        p2: request(SideId::P2),
    }
}

/// A side, as its own player sees it.
fn side_info(state: &BattleState, side: SideId) -> SideInfo {
    let info = state.side(side);
    SideInfo {
        id: side,
        name: info.name().to_owned(),
        pokemon: info
            .lineup()
            .iter()
            .enumerate()
            .map(|(place, &index)| {
                let pokemon = state.pokemon(PokemonId { side, index });
                PokemonInfo {
                    name: pokemon.name().to_owned(),
                    species: pokemon.base_species(),
                    gender: pokemon.gender(),
                    shiny: pokemon.shiny(),
                    hp: pokemon.hp(),
                    stats: *pokemon.base_stored_stats(),
                    status: pokemon.status(),
                    active: place < state.game_type().active_per_side(),
                    moves: pokemon.moves().iter().map(|slot| slot.id).collect(),
                    base_ability: pokemon.base_ability(),
                    ability: pokemon.ability(),
                    item: pokemon.item(),
                    commanding: pokemon.hp() > 0
                        && pokemon.volatiles().contains(commanding::COMMANDING_ID),
                    reviving: reviving(state, side, place),
                }
            })
            .collect(),
    }
}

/// Whether the Pokémon at a place in a side's lineup is shown as reviving with Revival
/// Blessing: Showdown's `reviving`, set for an active Pokémon while its slot keeps the
/// mark the move put there, whether or not this request asks it whom to revive, as when
/// its foe is asked first for a slot it passed for.
fn reviving(state: &BattleState, side: SideId, place: usize) -> bool {
    let Some(&slot) = state.slots().get(place) else {
        return false;
    };
    let active = state
        .at(Position::new(side, slot))
        .is_some_and(|id| state.pokemon(id).hp() > 0);
    active
        && state
            .side(side)
            .slot_conditions(slot)
            .get::<RevivalBlessing>()
            .is_some()
}
