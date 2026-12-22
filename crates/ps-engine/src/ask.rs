//! What each player is asked, worked out from the battle's state, as Showdown's
//! `getRequests` does. Nothing here changes the state or rolls.
//!
//! Showdown also works some of this out when it makes a request: which moves are
//! disabled and who is trapped. The engine does that in the step that ends at the
//! request (`next_turn.rs`), and keeps the answers in the state for this to read.

use crate::state::Progress;
use crate::{
    ActiveOptions, BattleState, MoveId, MoveOption, MoveTarget, PokemonId, PokemonInfo, Position,
    Request, Requests, SideId, SideInfo, TypeName, patch_data,
};

/// Each side's request.
///
/// # Panics
///
/// If the battle hasn't started, when there's nothing to ask.
pub(crate) fn requests(state: &BattleState) -> Requests {
    let request = |side| match state.progress {
        Progress::NotStarted => unreachable!("nothing is asked before the battle starts"),
        Progress::TeamPreview => Request::TeamPreview {
            bring: state.game_type().bring(),
            side: side_info(state, side),
        },
        Progress::Move => Request::Move {
            active: state
                .slots()
                .iter()
                .filter_map(|slot| state.at(Position::new(side, *slot)))
                .map(|id| options(state, id))
                .collect(),
            side: side_info(state, side),
        },
    };
    Requests {
        p1: request(SideId::P1),
        p2: request(SideId::P2),
    }
}

/// What a Pokémon on the field can do.
fn options(state: &BattleState, id: PokemonId) -> ActiveOptions {
    let patch = patch_data::patch(state.patch());
    let pokemon = state.pokemon(id);
    let mut moves: Vec<MoveOption> = pokemon
        .moves()
        .iter()
        .map(|slot| {
            let mut target = patch.moves[slot.id.as_str()].target;
            // Curse is a different move for Ghost types.
            if slot.id.as_str() == "curse" && !pokemon.types().contains(&TypeName::Ghost) {
                target = MoveTarget::Self_;
            }
            MoveOption {
                id: slot.id,
                pp: Some((slot.pp, slot.max_pp)),
                target: Some(target),
                disabled: slot.disabled || slot.pp == 0,
            }
        })
        .collect();
    if moves.iter().all(|option| option.disabled) {
        moves = vec![MoveOption {
            id: MoveId::new("struggle").expect("Struggle is a move"),
            pp: None,
            target: Some(MoveTarget::RandomNormal),
            disabled: false,
        }];
    }
    ActiveOptions {
        moves,
        can_mega: false,
        trapped: false,
        maybe_trapped: false,
        maybe_disabled: false,
        maybe_locked: false,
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
                    species: pokemon.species(),
                    gender: pokemon.gender(),
                    shiny: pokemon.shiny(),
                    hp: pokemon.hp(),
                    stats: *pokemon.stats(),
                    status: pokemon.status(),
                    active: place < state.game_type().active_per_side(),
                    moves: pokemon.moves().iter().map(|slot| slot.id).collect(),
                    base_ability: pokemon.base_ability(),
                    ability: pokemon.ability(),
                    item: pokemon.item(),
                    commanding: false,
                    reviving: false,
                }
            })
            .collect(),
    }
}
