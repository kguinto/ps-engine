//! Starting the next turn: what's worked out before the players choose their moves, as
//! Showdown's `endTurn` does before it makes its request.
//!
//! Each Pokémon on the field, in Showdown's order: forgets that it used an item last
//! turn (`item_history.rs`) unless this is the first turn, has its moves checked for being
//! disabled, forgets attacks by Pokémon no longer on the field and marks the rest as
//! from an earlier turn (`attacked_by.rs`), has who is trapped worked out, and, if it
//! hasn't fainted, counts another turn there. What stops it using a move or switching
//! out is kept in the state (`options.rs`).
//!
//! Showdown also warns a player that their Pokémon might be trapped, without saying
//! by what, if a foe's species could have Shadow Tag, Arena Trap or Magnet Pull. That
//! isn't supported yet, so the step stops there instead.

use std::borrow::Cow;

use crate::battle::Battle;
use crate::options;
use crate::state::Progress;

use crate::{Arg, LineKind, StepError};

/// Abilities that can trap, which a player is warned their foes might have.
const TRAPPING: [&str; 3] = ["arenatrap", "magnetpull", "shadowtag"];

/// Moves to the next turn and asks the players for their moves.
pub(crate) fn begin(battle: &mut Battle<'_>) -> Result<(), StepError> {
    // Showdown counts a turn on the field for everyone there before the first turn too,
    // so leads have one by the end of the first turn.
    battle.state.turn += 1;
    let first = battle.state.turn == 1;
    for (_, id) in battle.state.active() {
        if !first {
            battle.update_item_history(id, |history| history.used_this_turn = false);
        }
        options::disable(battle, id)?;
        battle.age_attacks(id);
        options::trap(battle, id)?;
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
        if battle.state.pokemon(id).hp() > 0 {
            battle.write_end_of_turn(id);
        }
    }
    let turn = i32::from(battle.state.turn);
    battle.add(LineKind::Turn, vec![Arg::Number(turn)]);
    battle.state.progress = Progress::Move;
    Ok(())
}
