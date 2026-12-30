//! Metronome's condition: its holder's attacks grow stronger each time it uses the same
//! one again, by a fifth more each time up to double, as Showdown's `metronome` condition
//! does. The item starts it as its holder comes in (`effects/items/metronome.rs`); it
//! goes when the holder leaves the field, saying nothing.
//!
//! As its holder tries to use a move (Showdown's `onTryMove`, priority -2, its hook
//! table's entry for the `TryMove` event, `try_move.rs`), it counts: one
//! more if the move is the one used last and that one worked last turn, and otherwise
//! back to 0. If the holder no longer has the item, the condition goes instead. A move
//! that calls another, as Sleep Talk does, doesn't count, but the move it calls does
//! (`called_move.rs`). A two-turn move's charge doesn't
//! count at all, as it stops before `TryMove` (`two_turn.rs`), and its strike counts one
//! more if the move used last was the same, and otherwise goes to 1. Showdown asks for
//! `twoturnmove` itself there, not for any lock (`options/lock.rs`), so a lock such as
//! Outrage's counts as any move used again does. Among the final modifiers to
//! damage (`damage.rs`), it gives ×4096, ×4915, ×5734, ×6553, ×7372 or ×8192 in 4096ths
//! by the count, from 0 to 5 or more.
//!
//! Showdown's `TryMove` has other handlers that go first, such as Damp's, which can stop
//! the move before Metronome counts.
//!
//! It also holds the state struct [`Metronome`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use super::{At, ConditionHooks, Volatile};
use crate::Visibility;
use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::damage::{Hit, Landed};
use crate::effects::{Hooks, ModifierResult, ModifyDamage};
use crate::moves::Usable;
use crate::trace::Bearer;
use crate::try_move::TryMove;
use crate::two_turn::TwoTurnMove;
use crate::{ItemId, MoveId, PokemonId, StepError};
use serde::{Deserialize, Serialize};

/// What the condition does beyond counting and strengthening attacks.
pub(crate) const HOOKS: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: None,
    end: None,
    // Showdown doesn't mark it `noCopy`, so Baton Pass passes it on.
    no_copy: false,
    // It has no line of its own.
    visibility: Visibility::Internal,
};

/// The multipliers by the count, in 4096ths.
const BOOSTS: [u32; 6] = [4096, 4915, 5734, 6553, 7372, 8192];

/// The item, which is also the condition's effect.
pub(crate) fn item() -> ItemId {
    ItemId::new("metronome").expect("an item")
}

/// Counts a move its holder is trying to use: Showdown's `onTryMove` for the condition.
/// It never stops the move.
#[expect(
    clippy::unnecessary_wraps,
    reason = "every handler in the event runner can stop the battle"
)]
fn try_move(
    battle: &mut Battle<'_>,
    _: Bearer,
    user: PokemonId,
    _: Option<PokemonId>,
    usable: &Usable,
) -> Result<bool, StepError> {
    let pokemon = battle.state.pokemon(user);
    let Some(&state) = pokemon.volatiles().get::<Metronome>() else {
        return Ok(true);
    };
    if !battle.has_item(user, item().as_str()) {
        battle.remove_condition(At::Volatile(user, "metronome"));
        return Ok(true);
    }
    if usable.data.calls_move == Some(true) {
        return Ok(true);
    }
    let same = state.last_move == Some(usable.id);
    // The strike of a two-turn move counts even though its charge didn't work: from 1 if
    // the move before it was another.
    let num_consecutive = if same && pokemon.turn_history().move_last_turn.worked() {
        state.num_consecutive.saturating_add(1)
    } else if pokemon.volatiles().get::<TwoTurnMove>().is_some() {
        if same {
            state.num_consecutive.saturating_add(1)
        } else {
            1
        }
    } else {
        0
    };
    let counted = Metronome {
        last_move: Some(usable.id),
        num_consecutive,
    };
    if counted != state {
        battle.change_volatile(user, Volatile::Metronome(counted));
    }
    Ok(true)
}

/// What the condition does: it counts its holder's moves as they're tried, and makes its
/// attacks one of the final modifiers to damage, at priority 0.
pub(crate) const EVENTS: Hooks = Hooks {
    try_move: Some(TryMove {
        priority: -2,
        run: try_move,
    }),
    modify_damage: Some(ModifyDamage {
        priority: 0,
        run: boost,
    }),
    ..Hooks::NONE
};

#[expect(
    clippy::unnecessary_wraps,
    reason = "every handler in a calculation can stop the battle"
)]
fn boost(battle: &mut Battle<'_>, holder: Bearer, _: &Hit<'_>, _: Landed) -> ModifierResult {
    let Some(holder) = holder.pokemon() else {
        return Ok(None);
    };
    let Some(state) = battle.state.pokemon(holder).volatiles().get::<Metronome>() else {
        return Ok(None);
    };
    let count = usize::from(state.num_consecutive.min(5));
    Ok((count > 0).then(|| Modifier::of(BOOSTS[count])))
}

/// Metronome's count, which Showdown keeps in the condition's `effectState`: the move its
/// holder last tried to use, and how many times in a row it has used it after the first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Metronome {
    /// The move it last tried to use, or `None` before any: Showdown's `lastMove`.
    pub last_move: Option<MoveId>,
    /// How many times in a row it has used that move after the first:
    /// Showdown's `numConsecutive`.
    pub num_consecutive: u8,
}
