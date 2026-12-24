//! Starting the next turn: what's worked out before the players choose their moves, as
//! Showdown's `endTurn` does before it makes its request.
//!
//! Each Pokémon on the field counts another turn there, forgets attacks by Pokémon no
//! longer on the field and marks the rest as from an earlier turn (`attacked_by.rs`),
//! and has its moves checked for being disabled. A move that can't be used twice in a
//! row, such as Gigaton Hammer, is disabled if it was the last one used. A Pokémon
//! locked in by its Choice item can only use the move it's locked into, which the lock
//! keeps, as Showdown's does; the lock ends if the item isn't a Choice item any more or
//! the Pokémon doesn't know the move. In Champions, from patch 2026.9.9, Last Resort
//! disables itself until its user has used each of its other moves, or if it has no
//! others. Fake Out and First Impression disable themselves once their user has acted,
//! which only an attack can follow, and attacks aren't supported yet. A foe's Imprison
//! disables the moves its user knows, out of sight (`moves/imprison.rs`). A Pokémon's
//! own effects can disable moves, as Assault Vest disables status moves, and so can
//! Disable, Taunt and Torment on it (`moves/disable.rs`, `moves/taunt.rs`,
//! `moves/torment.rs`), and Throat Chop's condition on it, which disables sound moves.
//! Gravity disables moves that need to be in the air (`moves/gravity.rs`). Other
//! abilities, items and moves that disable moves aren't ported, so a battle has stopped
//! before one can come in or be used. Who is trapped is worked out too (`trapping.rs`).
//!
//! Showdown also warns a player that their Pokémon might be trapped, without saying
//! by what, if a foe's species could have Shadow Tag, Arena Trap or Magnet Pull. That
//! isn't supported yet, so the step stops there instead.

use std::borrow::Cow;

use crate::battle::Battle;
use crate::effects;
use crate::moves::{imprison, throatchop};
use crate::state::Progress;
use crate::trapping;
use ps_data::MoveFlag;

use crate::conditions::{At, ChoiceLock};
use crate::{Arg, LineKind, MoveId, MoveSlot, PatchId, PokemonId, StepError};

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
        let imprisoned = imprison::blocked(battle, id);
        // The Pokémon's own effects that disable moves, such as Assault Vest, and its
        // conditions that do: Disable, Taunt, Torment and Throat Chop.
        let disabled_by_effects: Vec<_> = battle
            .state
            .pokemon(id)
            .moves()
            .iter()
            .map(|slot| {
                effects::of(battle, id)
                    .into_iter()
                    .filter_map(|(_, hooks)| hooks.disable_move)
                    .any(|disables| disables(battle, id, slot.id))
                    || throatchop::blocks(battle, id, slot.id)
                    || crate::moves::disable::disables(battle, id, slot.id)
                    || crate::moves::taunt::disables(battle, id, slot.id)
                    || crate::moves::torment::disables(battle, id, slot.id)
            })
            .collect();
        let locked = choice_lock(battle, id);
        let gravity = crate::moves::gravity::on(battle);
        let patch = battle.patch;
        let maybe_disabled = imprisoned.is_some();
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
        // Nothing in this loop reads a slot's `disabled` or `hidden` as it was: Showdown
        // clears them before it runs `DisableMove` (`battle.ts`, `endTurn`), so each turn
        // sets them afresh from what disables the move now, and the writes only trace
        // those that change.
        for (slot, by_effect) in slots.iter().zip(disabled_by_effects) {
            let twice = patch.moves[slot.id.as_str()]
                .flags
                .contains(&MoveFlag::Cantusetwice)
                && last == Some(slot.id);
            let other = locked.is_some_and(|id| id != slot.id);
            let grounded = gravity
                && patch.moves[slot.id.as_str()]
                    .flags
                    .contains(&MoveFlag::Gravity);
            let shown = by_effect
                || grounded
                || twice
                || other
                || (last_resort_disables && slot.id.as_str() == "lastresort" && others_unused);
            // A move disabled out of sight stays hidden only if nothing else disables it.
            let hidden = imprisoned
                .as_ref()
                .is_some_and(|ids| ids.contains(&slot.id));
            battle.write_disabled(id, slot.id, shown || hidden, hidden && !shown);
        }
    }
    let turn = i32::from(battle.state.turn);
    battle.add(LineKind::Turn, vec![Arg::Number(turn)]);
    battle.state.progress = Progress::Move;
    Ok(())
}

/// The move a Pokémon's Choice lock holds it to, as Showdown's `onDisableMove` for the
/// lock. The lock ends if the Pokémon's item isn't a Choice item any more, or it doesn't
/// know the move.
fn choice_lock(battle: &mut Battle<'_>, id: PokemonId) -> Option<MoveId> {
    let pokemon = battle.state.pokemon(id);
    let locked = pokemon.volatiles().get::<ChoiceLock>()?.move_id;
    let choice = pokemon
        .item()
        .is_some_and(|item| battle.patch.items[item.as_str()].is_choice == Some(true));
    if choice && pokemon.moves().iter().any(|slot| slot.id == locked) {
        return Some(locked);
    }
    battle.remove_condition(At::Volatile(id, "choicelock"));
    None
}
