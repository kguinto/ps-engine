//! Metronome's condition: its holder's attacks grow stronger each time it uses the same
//! one again, by a fifth more each time up to double, as Showdown's `metronome` condition
//! does. The item starts it as its holder comes in (`effects/items/metronome.rs`); it
//! goes when the holder leaves the field, saying nothing.
//!
//! As its holder tries to use a move (Showdown's `TryMove`, priority -2), it counts: one
//! more if the move is the one used last and that one worked last turn, and otherwise
//! back to 0. If the holder no longer has the item, the condition goes instead. A move
//! that calls another doesn't count, and Showdown counts a two-turn move's second turn
//! differently; neither kind of move is ported. Among the final modifiers to damage
//! (`damage.rs`), it gives ×4096, ×4915, ×5734, ×6553, ×7372 or ×8192 in 4096ths by the
//! count, from 0 to 5 or more.
//!
//! Showdown's `TryMove` has other handlers, such as Damp's, which go first and can stop
//! the move before Metronome counts. None is ported, so this is the only one asked.

use super::{At, ConditionHooks, Metronome, Volatile};
use crate::battle::Battle;
use crate::damage::Hit;
use crate::effects::Gathered;
use crate::modifier::Modifier;
use crate::moves::Usable;
use crate::{Effect, ItemId, PokemonId};

/// What the condition does beyond counting and strengthening attacks.
pub(crate) const HOOKS: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: None,
    end: None,
    // Showdown doesn't mark it `noCopy`, so Baton Pass passes it on.
    no_copy: false,
    drag_out: None,
};

/// The multipliers by the count, in 4096ths.
const BOOSTS: [u32; 6] = [4096, 4915, 5734, 6553, 7372, 8192];

/// The item, which is also the condition's effect.
pub(crate) fn item() -> ItemId {
    ItemId::new("metronome").expect("an item")
}

/// Counts a move its holder is trying to use: Showdown's `onTryMove` for the condition.
pub(crate) fn try_move(battle: &mut Battle<'_>, user: PokemonId, usable: &Usable) {
    let pokemon = battle.state.pokemon(user);
    let Some(&state) = pokemon.volatiles().get::<Metronome>() else {
        return;
    };
    if pokemon.item() != Some(item()) {
        battle.remove_condition(At::Volatile(user, "metronome"));
        return;
    }
    if usable.data.calls_move == Some(true) {
        return;
    }
    let repeated = state.last_move == Some(usable.id) && pokemon.move_worked_last_turn();
    let num_consecutive = if repeated {
        state.num_consecutive.saturating_add(1)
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
}

/// The condition's handler among the final modifiers to damage, if its holder has it.
pub(crate) fn damage_handler(battle: &Battle<'_>, user: PokemonId) -> Option<Gathered<DamageRun>> {
    battle.state.pokemon(user).volatiles().get::<Metronome>()?;
    Some(Gathered {
        holder: user,
        effect: Effect::Item(item()),
        priority: 0,
        sub_order: 2,
        hook: boost,
    })
}

/// How a final modifier to damage is worked out (`effects::ModifyDamage`).
pub(crate) type DamageRun = fn(&mut Battle<'_>, PokemonId, &Hit<'_>, i8) -> Option<Modifier>;

fn boost(battle: &mut Battle<'_>, holder: PokemonId, _: &Hit<'_>, _: i8) -> Option<Modifier> {
    let state = battle
        .state
        .pokemon(holder)
        .volatiles()
        .get::<Metronome>()?;
    let count = usize::from(state.num_consecutive.min(5));
    (count > 0).then(|| Modifier::of(BOOSTS[count]))
}
