//! What stops a Pokémon using a move or switching out this turn, worked out as the turn
//! starts and kept in the state, as Showdown keeps `moveSlot.disabled` and
//! `pokemon.trapped`. This is the one place that writes them; the options
//! (`offered.rs`) and the check of a choice (`turn_choice.rs`) only read them.
//!
//! [`disable`] clears each slot's disabled mark and sets it afresh, as Showdown's
//! `endTurn` does: first the Pokémon's effects, its foes' and the field's answer the
//! `DisableMove` event (`disable_move.rs`), as Assault Vest disables status moves, or a
//! foe's Imprison disables moves out of sight. Then each move's own rules: a move that
//! can't be used twice in a row, such as Gigaton Hammer, is disabled if it was the last
//! one used, and in Champions, from patch 2026.9.9, Last Resort disables itself until
//! its user has used each of its other moves, or if it has no others. Fake Out and
//! First Impression disable themselves once their user has acted, which only an attack
//! can follow, and attacks aren't supported yet. Other abilities, items and moves that
//! disable moves aren't ported, so a battle has stopped before one can come in or be
//! used.
//!
//! [`trap`] works out whether the Pokémon is trapped, and whether its player is told
//! it might be, from the `TrapPokemon` and `MaybeTrapPokemon` events
//! (`trap_pokemon.rs`). A Pokémon locked into something, such as recharging or striking
//! with a two-turn move, is trapped too, openly (`lock.rs`): Showdown sets that as
//! it makes the request (`getMoveRequestData`), which comes to the same thing, as
//! nothing between the two changes a lock.
//!
//! Every write goes through the state's writes, which trace only what changes.

use ps_data::MoveFlag;

use crate::battle::Battle;
use crate::pokemon::Trapping;
use crate::{MoveSlot, PatchId, PokemonId, StepError, disable_move, trap_pokemon};

use super::lock;

/// The first patch in which Last Resort disables itself.
const LAST_RESORT_DISABLES: PatchId = PatchId {
    year: 2026,
    month: 9,
    day: 9,
};

/// Sets which of a Pokémon's moves are disabled this turn, and whether its player is
/// told only that one might be.
///
/// # Errors
///
/// If a `DisableMove` handler returns one, or its tie's roll can't be made.
pub(crate) fn disable(battle: &mut Battle<'_>, id: PokemonId) -> Result<(), StepError> {
    // Showdown clears every slot's `disabled` before it runs `DisableMove`, so each turn
    // sets them afresh from what disables the move now, and the writes only trace those
    // that change.
    let disabled = disable_move::run(battle, id)?;
    let maybe_disabled = disabled.maybe_disabled;
    battle.update_unseen(id, |unseen| {
        unseen.maybe_disabled = maybe_disabled;
        unseen.maybe_locked = false;
    });
    let patch = battle.patch;
    let last_resort_disables = battle.state.patch() >= LAST_RESORT_DISABLES;
    let pokemon = battle.state.pokemon(id);
    let last = pokemon.last_move();
    let others_unused = pokemon.moves().len() < 2
        || pokemon
            .moves()
            .iter()
            .any(|slot| !slot.used && slot.id.as_str() != "lastresort");
    let slots: Vec<MoveSlot> = pokemon.moves().to_vec();
    // Then each move's own `DisableMove`, and the check for a move that can't be used
    // twice in a row.
    for slot in &slots {
        let twice = patch.moves[slot.id.as_str()]
            .flags
            .contains(&MoveFlag::Cantusetwice)
            && last == Some(slot.id);
        let shown = disabled.shown(slot.id)
            || twice
            || (last_resort_disables && slot.id.as_str() == "lastresort" && others_unused);
        // A move disabled out of sight stays hidden only if nothing else disables it.
        let hidden = !shown && disabled.hidden(slot.id);
        battle.write_disabled(id, slot.id, shown || hidden, hidden);
    }
    Ok(())
}

/// Sets whether a Pokémon is trapped this turn, forgetting whether it was last turn, and
/// whether its player is told only that it might be.
///
/// # Errors
///
/// If a tie's roll can't be made.
pub(crate) fn trap(battle: &mut Battle<'_>, id: PokemonId) -> Result<(), StepError> {
    let traps = trap_pokemon::run(battle, id)?;
    let trapped = if lock::locked_move(&battle.state, id).is_some() {
        Trapping::Openly
    } else {
        traps.trapped
    };
    battle.write_trapped(id, trapped);
    battle.update_unseen(id, |unseen| unseen.maybe_trapped = traps.maybe_trapped);
    Ok(())
}
