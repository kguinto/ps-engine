//! Starting the next turn: what's worked out before the players choose their moves, as
//! Showdown's `endTurn` does before it makes its request.
//!
//! Each Pokémon on the field has its moves checked for being disabled. In Champions,
//! from patch 2026.9.9, Last Resort disables itself until its user has used each of its
//! other moves, or if it has no others. Fake Out and First Impression disable themselves
//! once their user has acted, which can't have happened before the first turn. Abilities
//! and items that disable moves or trap Pokémon aren't ported, so a battle has stopped
//! before one can come in.
//!
//! Showdown also warns a player that their Pokémon might be trapped, without saying
//! by what, if a foe's species could have Shadow Tag, Arena Trap or Magnet Pull. That
//! isn't supported yet, so the step stops there instead.

use std::borrow::Cow;

use crate::battle::Battle;
use crate::state::Progress;
use crate::{Arg, LineKind, PatchId, StepError};

/// The first patch in which Last Resort disables itself.
const LAST_RESORT_DISABLES: PatchId = PatchId {
    year: 2026,
    month: 9,
    day: 9,
};

/// Abilities that can trap, which a player is warned their foes might have.
const TRAPPING: [&str; 3] = ["arenatrap", "magnetpull", "shadowtag"];

/// Moves to the next turn and asks the players for their moves.
pub(crate) fn begin(battle: &mut Battle<'_>) -> Result<(), StepError> {
    battle.state.turn += 1;
    for (_, id) in battle.state.active() {
        for foe in battle.foes(id) {
            let foe = battle.state.pokemon(foe);
            let species = &battle.patch.pokedex[foe.species().data_id()].abilities;
            let possible = [
                Some(&species.first),
                species.second.as_ref(),
                species.hidden.as_ref(),
                species.special.as_ref(),
            ];
            let traps = possible.into_iter().flatten().any(|name| {
                let ability = ps_data::to_id(name);
                ability != foe.ability().as_str() && TRAPPING.contains(&ability.as_str())
            });
            if traps {
                return Err(StepError::Unported(Cow::Borrowed(
                    "warning that a foe might trap",
                )));
            }
        }
        let last_resort_disables = battle.state.patch() >= LAST_RESORT_DISABLES;
        let pokemon = battle.state.pokemon_mut(id);
        let others_unused = pokemon.moves().len() < 2
            || pokemon
                .moves()
                .iter()
                .any(|slot| !slot.used && slot.id.as_str() != "lastresort");
        for slot in pokemon.moves_mut() {
            slot.disabled =
                last_resort_disables && slot.id.as_str() == "lastresort" && others_unused;
        }
    }
    let turn = i32::from(battle.state.turn);
    battle.add(LineKind::Turn, vec![Arg::Number(turn)]);
    battle.state.progress = Progress::Move;
    Ok(())
}
