//! Starting the next turn: what's worked out before the players choose their moves, as
//! Showdown's `endTurn` does before it makes its request.
//!
//! Each Pokémon on the field counts another turn there, forgets attacks by Pokémon no
//! longer on the field and marks the rest as from an earlier turn (`attacked_by.rs`),
//! and has its moves checked for being disabled. First its effects, its foes' and the
//! field's answer the `DisableMove` event (`disable_move.rs`), as Assault Vest disables
//! status moves, or a foe's Imprison disables moves out of sight. Then each move's own
//! rules: a move that can't be used twice in a row, such as Gigaton Hammer, is
//! disabled if it was the last one used, and in Champions, from patch 2026.9.9, Last
//! Resort disables itself until its user has used each of its other moves, or if it has
//! no others. Fake Out and First Impression disable themselves once their user has
//! acted, which only an attack can follow, and attacks aren't supported yet. Other
//! abilities, items and moves that disable moves aren't ported, so a battle has stopped
//! before one can come in or be used. Who is trapped is worked out too (`trapping.rs`).
//!
//! Showdown also warns a player that their Pokémon might be trapped, without saying
//! by what, if a foe's species could have Shadow Tag, Arena Trap or Magnet Pull. That
//! isn't supported yet, so the step stops there instead.

use std::borrow::Cow;

use crate::battle::Battle;
use crate::disable_move;
use crate::state::Progress;
use crate::trapping;
use ps_data::MoveFlag;

use crate::{Arg, LineKind, MoveSlot, PatchId, StepError};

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
    // Showdown counts a turn on the field for everyone there before the first turn too,
    // so leads have one by the end of the first turn.
    battle.state.turn += 1;
    for (_, id) in battle.state.active() {
        if battle.state.pokemon(id).hp() > 0 {
            battle.write_end_of_turn(id);
        }
        battle.age_attacks(id);
        trapping::work_out(battle, id);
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
        // Showdown clears every slot's `disabled` before it runs `DisableMove`
        // (`battle.ts`, `endTurn`), so each turn sets them afresh from what disables the
        // move now, and the writes only trace those that change.
        let disabled = disable_move::run(battle, id)?;
        let patch = battle.patch;
        let maybe_disabled = disabled.maybe_disabled;
        battle.update_unseen(id, |unseen| {
            unseen.maybe_disabled = maybe_disabled;
            unseen.maybe_locked = false;
        });
        let pokemon = battle.state.pokemon(id);
        let last = pokemon.last_move();
        let others_unused = pokemon.moves().len() < 2
            || pokemon
                .moves()
                .iter()
                .any(|slot| !slot.used && slot.id.as_str() != "lastresort");
        let slots: Vec<MoveSlot> = pokemon.moves().to_vec();
        // Then each move's own `DisableMove`, and the check for a move that can't be
        // used twice in a row.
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
    }
    let turn = i32::from(battle.state.turn);
    battle.add(LineKind::Turn, vec![Arg::Number(turn)]);
    battle.state.progress = Progress::Move;
    Ok(())
}
