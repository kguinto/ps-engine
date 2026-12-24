//! What each player is asked, worked out from the battle's state, as Showdown's
//! `getRequests` does. Nothing here changes the state or rolls.
//!
//! Showdown also works some of this out when it makes a request: which moves are
//! disabled and who is trapped. The engine does that in the step that ends at the
//! request (`next_turn.rs`), and keeps the answers in the state for this to read.
//!
//! The last Pokémon on a side's field has some things hidden from its player, as in
//! Showdown's `getMoveRequestData`: a move disabled out of sight looks usable, and the
//! request says only that a move might be disabled, or that it might be locked into one
//! or trapped. In singles the only Pokémon is the last, so it has this (`maybeDisabled`,
//! `maybeLocked` and `maybeTrapped`). A refused choice can show them, and what it showed
//! is in the state (`reveal.rs`). Showdown edits the request it sent rather than making
//! a new one, so whether to offer Struggle is still decided by what the request first
//! showed.
//!
//! A Pokémon that can Mega Evolve is offered it, unless it's offered only Struggle or is
//! locked, as Showdown leaves it out when a Pokémon is locked into a move.
//!
//! A Pokémon that has to recharge is offered only Recharge, and one striking with a
//! two-turn move only that move; either is told it's trapped, with nothing hidden
//! (`recharge.rs`, `two_turn.rs`).
//!
//! A Pokémon that used Revival Blessing is shown as `reviving` while its player is asked
//! whom to revive.

use crate::pokemon::Trapped;
use crate::state::Progress;
use crate::{
    ActiveOptions, BattleState, Locked, MoveId, MoveOption, MoveSlot, MoveTarget, PokemonId,
    PokemonInfo, Position, Request, Requests, SideId, SideInfo, TypeName, patch_data, recharge,
    reveal, two_turn,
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
                .map(|(position, id)| options(state, position, id))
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

/// Whether the request shows a move as disabled, given whether it hides moves disabled
/// out of sight.
fn shown_disabled(slot: &MoveSlot, hiding: bool) -> bool {
    slot.pp == 0 || (slot.disabled && !(slot.hidden && hiding))
}

/// Whether a Pokémon on the field is offered only Struggle, as Showdown's
/// `getMoveRequestData` when it shows every move as disabled. That's decided by what the
/// request first showed, not by what a refused choice showed since.
pub(crate) fn offers_only_struggle(state: &BattleState, position: Position, id: PokemonId) -> bool {
    let last = reveal::is_last_active(state, position);
    state
        .pokemon(id)
        .moves()
        .iter()
        .all(|slot| shown_disabled(slot, last))
}

/// What a Pokémon on the field can do.
pub(crate) fn options(state: &BattleState, position: Position, id: PokemonId) -> ActiveOptions {
    let patch = patch_data::patch(state.patch());
    let pokemon = state.pokemon(id);
    // Locked into recharging or a move, it's told it's trapped, and nothing is hidden.
    let locked = if recharge::must(pokemon) {
        Some(Locked::Recharge)
    } else {
        two_turn::locked(pokemon).map(|(id, _)| Locked::Move(id))
    };
    if locked.is_some() {
        return ActiveOptions {
            moves: Vec::new(),
            locked,
            can_mega: false,
            trapped: true,
            maybe_trapped: false,
            maybe_disabled: false,
            maybe_locked: false,
        };
    }
    let last = reveal::is_last_active(state, position);
    let hides = reveal::hides(state, position);
    let hides_disabled = reveal::hides_disabled(state, position);
    let revealed = state.revealed(position);
    let mut moves: Vec<MoveOption> = pokemon
        .moves()
        .iter()
        .map(|slot| {
            let mut target = patch.moves[slot.id.as_str()].target;
            // Curse is a different move for Ghost types.
            if slot.id.as_str() == "curse" && !pokemon.types().contains(&TypeName::Ghost) {
                target = MoveTarget::Self_;
            }
            let refused = revealed.refused.contains(&slot.id);
            MoveOption {
                id: slot.id,
                pp: Some((slot.pp, slot.max_pp)),
                target: Some(target),
                disabled: shown_disabled(slot, hides_disabled) || refused,
                refused,
            }
        })
        .collect();
    let struggles = offers_only_struggle(state, position, id);
    if struggles {
        moves = vec![MoveOption {
            id: MoveId::new("struggle").expect("Struggle is a move"),
            pp: None,
            target: Some(MoveTarget::RandomNormal),
            disabled: false,
            refused: false,
        }];
    }
    let unseen = pokemon.unseen;
    // Being trapped is only said when there's someone to switch to. The last Pokémon on
    // the field is told only that it might be, until trying to switch shows it.
    let can_switch = can_switch_in(state, position.side);
    let trapped_shown = match pokemon.trapped {
        Trapped::No => false,
        Trapped::Hidden => !last || revealed.trapped,
        Trapped::Openly => true,
    };
    ActiveOptions {
        moves,
        locked: None,
        can_mega: pokemon.can_mega_evolve().is_some() && !struggles,
        trapped: can_switch && trapped_shown,
        maybe_trapped: can_switch && last && !trapped_shown && unseen.maybe_trapped,
        maybe_disabled: hides_disabled && unseen.maybe_disabled,
        maybe_locked: hides && (unseen.maybe_locked || unseen.maybe_disabled),
    }
}

/// Whether the side has a Pokémon that could switch in: one it brought that isn't on
/// the field and hasn't fainted. Showdown's `canSwitch`.
fn can_switch_in(state: &BattleState, side: SideId) -> bool {
    state.side(side).lineup()[state.active_per_side().min(state.side(side).lineup().len())..]
        .iter()
        .any(|&index| state.pokemon(PokemonId { side, index }).hp() > 0)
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
                    reviving: reviving(state, side, place),
                }
            })
            .collect(),
    }
}

/// Whether the Pokémon at a place in a side's lineup is asked whom to revive with
/// Revival Blessing: Showdown's `reviving`, set while its slot condition is there.
fn reviving(state: &BattleState, side: SideId, place: usize) -> bool {
    state.reviving().is_some_and(|at| {
        at.side == side && state.slots().iter().position(|&slot| slot == at.slot) == Some(place)
    })
}
