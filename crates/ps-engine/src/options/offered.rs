//! What a Pokémon on the field is offered, read from the state alone, as Showdown's
//! `getMoveRequestData` works it out. Nothing here changes the state or rolls.
//!
//! What stops a move or a switch was worked out as the turn started and kept in the
//! state (`restrictions.rs`); this reads it, with the lock (`lock.rs`) and what refused
//! choices have shown since (`reveal.rs`).
//!
//! The last Pokémon on a side's field has some things hidden from its player: a move
//! disabled out of sight looks usable, and it's told only that a move might be
//! disabled, or that it might be locked into one or trapped. In singles the only
//! Pokémon is the last, so it has this (`maybeDisabled`, `maybeLocked` and
//! `maybeTrapped`). Showdown edits the request it sent rather than making a new one when
//! a refused choice shows something, so whether to offer Struggle is still decided by
//! what the request first showed.

use crate::pokemon::Trapping;
use crate::{
    ActiveOptions, BattleState, MoveId, MoveOption, MoveSlot, MoveTarget, PokemonId, Position,
    SideId, moves, patch_data, reveal,
};

use super::lock;

/// What a Pokémon on the field is offered.
pub(crate) fn offered(state: &BattleState, position: Position, id: PokemonId) -> ActiveOptions {
    let patch = patch_data::patch(state.patch());
    let pokemon = state.pokemon(id);
    // Locked into recharging or a move, it's told it's trapped, and nothing is hidden.
    let locked = lock::locked_move(state, id);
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
            let target = moves::offered_target_type(patch, pokemon, slot.id);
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
        Trapping::No => false,
        Trapping::Hidden => !last || revealed.trapped,
        Trapping::Openly => true,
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

/// Whether the request shows a move as disabled, given whether it hides moves disabled
/// out of sight.
fn shown_disabled(slot: &MoveSlot, hiding: bool) -> bool {
    slot.pp == 0 || (slot.disabled && !(slot.hidden && hiding))
}

/// Whether a Pokémon on the field is offered only Struggle, as Showdown's
/// `getMoveRequestData` when it shows every move as disabled. That's decided by what the
/// request first showed, not by what a refused choice showed since.
fn offers_only_struggle(state: &BattleState, position: Position, id: PokemonId) -> bool {
    let last = reveal::is_last_active(state, position);
    state
        .pokemon(id)
        .moves()
        .iter()
        .all(|slot| shown_disabled(slot, last))
}

/// Whether the side has a Pokémon that could switch in: one it brought that isn't on
/// the field and hasn't fainted. Showdown's `canSwitch`.
fn can_switch_in(state: &BattleState, side: SideId) -> bool {
    state.side(side).lineup()[state.active_per_side().min(state.side(side).lineup().len())..]
        .iter()
        .any(|&index| state.pokemon(PokemonId { side, index }).hp() > 0)
}
