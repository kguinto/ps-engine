//! The Curse glitch: when Color Change or Trick-or-Treat makes a Pokémon in its side's
//! second slot a Ghost type before it uses Curse this turn, its Curse is aimed at its
//! side's first slot, its partner, as Showdown sets the action's `targetLoc` to -1.
//!
//! Showdown does it only in a battle with two Pokémon on each side, and finds the action
//! with `willMove`, which here is the Pokémon's move action still waiting in the turn's
//! queue (`Battle::queue`). It changes nothing for a Curse chosen by a Pokémon that
//! wasn't a Ghost type, whose queue entry Champions aims at its user whatever position it
//! names (`moves/curse.rs`), so it only matters for a Pokémon that was partly a Ghost type
//! as it chose Curse and that Color Change makes only a Ghost type: its Curse is then
//! aimed at its partner, and so at a foe at random.

use crate::battle::Battle;
use crate::use_move::Chosen;
use crate::{PokemonId, Position, Slot};

/// Aims the Curse `pokemon` is still to use this turn at its partner, if it's in its
/// side's second slot.
pub(crate) fn aim_at_partner(battle: &mut Battle<'_>, pokemon: PokemonId) {
    let Some(position) = battle.state.position(pokemon) else {
        return;
    };
    if position.slot != Slot::B || battle.state.pokemon(pokemon).hp() == 0 {
        return;
    }
    let curse = |chosen: Chosen| matches!(chosen, Chosen::Move(id) if id.as_str() == "curse");
    if let Some((action, _)) = battle
        .queue
        .iter_mut()
        .find(|(action, _)| action.user == pokemon)
        && curse(action.id)
        && action.target != Some(position)
    {
        action.target = Some(Position {
            side: position.side,
            slot: Slot::A,
        });
    }
}
