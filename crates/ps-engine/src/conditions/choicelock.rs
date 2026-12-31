//! A Choice item's lock: its holder can only use the move it first used with the item,
//! which the lock keeps (Showdown's `effectState.move`).
//!
//! Using a move with a Choice item starts it, as Showdown's `onModifyMove` for the item
//! does (`use_move.rs`). Showdown's lock refuses to start for a move that was bounced
//! back, as by Magic Bounce (`bounced_move.rs`), or Snatched, which isn't ported. As each
//! turn starts, every other move is disabled, and the lock ends if the item isn't a
//! Choice item any more or the Pokémon doesn't know the move: Showdown's
//! `onDisableMove`, in the `DisableMove` event (`disable_move.rs`). It lasts until then,
//! or until its holder leaves the field.
//!
//! Before its holder moves, the lock ends, silently, if the item isn't a Choice item any
//! more: Showdown's `onBeforeMove`, at priority 0, last of the handlers there
//! (`move_checks.rs`). That handler also makes any move but the locked one or Struggle
//! fail, writing its own `move` line, marked `[still]`, then `-fail|p1a: Garchomp`, with
//! no PP lost: a Pokémon can choose another move while it ignores its item, as in Magic
//! Room, and that room can end before the move.
//!
//! Showdown neither disables the other moves nor refuses them when its holder is
//! `ignoringItem`, which Klutz and Magic Room cause (`ignored_items.rs`).
//!
//! A Choice item ends the lock as it starts ([`START`]): as its holder comes in, which
//! changes nothing, as a Pokémon loses its conditions as it leaves the field, and as it's
//! given to a Pokémon, as by Trick (`item_transfer.rs`), so a Pokémon that swaps one
//! Choice item for another isn't held to the move it used.
//!
//! It also holds the state struct [`ChoiceLock`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use super::{At, ConditionHooks, Volatile};
use crate::battle::Battle;
use crate::disable_move::disable_each;
use crate::effects::Hooks;
use crate::move_checks::BeforeMove;
use crate::trace::Bearer;
use crate::{Arg, Effect, MoveId, PokemonId, StepError, Tag, Visibility};
use serde::{Deserialize, Serialize};

/// What the condition does at the moments the event runner runs: as each turn starts,
/// it disables every move but the one it holds, or ends if its holder's item isn't a
/// Choice item any more or its holder doesn't know the move.
pub(crate) const EVENTS: Hooks = Hooks {
    before_move: Some(BeforeMove {
        priority: 0,
        run: before_move,
    }),
    disable_move: Some(|battle, _, pokemon, disabled| {
        let holder = battle.state.pokemon(pokemon);
        let Some(locked) = holder
            .volatiles()
            .get::<ChoiceLock>()
            .map(|lock| lock.move_id)
        else {
            return Ok(());
        };
        let choice = holder
            .item()
            .is_some_and(|item| battle.patch.items[item.as_str()].is_choice == Some(true));
        if !choice || !holder.moves().iter().any(|slot| slot.id == locked) {
            battle.remove_condition(At::Volatile(pokemon, "choicelock"));
            return Ok(());
        }
        // A holder that ignores its item, as with Klutz, keeps the lock but isn't held
        // to it.
        if battle.ignoring_item(pokemon) {
            return Ok(());
        }
        disable_each(battle, pokemon, disabled, |id| id != locked);
        Ok(())
    }),
    ..Hooks::NONE
};

/// The lock's `onBeforeMove`: it ends if its holder's item isn't a Choice item any more,
/// and makes any other move than the locked one or Struggle fail, unless its holder
/// ignores its item.
fn before_move(
    battle: &mut Battle<'_>,
    _: Bearer,
    user: PokemonId,
    id: MoveId,
) -> Result<bool, StepError> {
    let holder = battle.state.pokemon(user);
    let Some(locked) = holder
        .volatiles()
        .get::<ChoiceLock>()
        .map(|lock| lock.move_id)
    else {
        return Ok(true);
    };
    let choice = holder
        .item()
        .is_some_and(|item| battle.patch.items[item.as_str()].is_choice == Some(true));
    if !choice {
        battle.remove_condition(At::Volatile(user, "choicelock"));
        return Ok(true);
    }
    if battle.ignoring_item(user) || id == locked || crate::moves::struggle::is(id) {
        return Ok(true);
    }
    let args = vec![
        battle.pokemon_arg(user),
        Arg::Effect(Effect::Move(id)),
        Arg::Text("".into()),
    ];
    battle.add_move_line(args);
    battle.attr_last_move(Tag::Still, None)?;
    battle.add_fail(user);
    Ok(false)
}

/// A Choice item locks its holder into the move it uses, as Showdown's `onModifyMove`
/// for it, unless it's locked already (`use_move.rs`).
pub(crate) fn lock(battle: &mut Battle<'_>, user: PokemonId, id: MoveId) {
    if would_lock(battle, user) {
        let lock = Volatile::ChoiceLock(ChoiceLock { move_id: id });
        battle.start_volatile(user, lock, None);
    }
}

/// Whether a Choice item's `onModifyMove` would add its lock to `user`: it holds one, its
/// item acts, and it isn't locked already.
pub(crate) fn would_lock(battle: &Battle<'_>, user: PokemonId) -> bool {
    let pokemon = battle.state.pokemon(user);
    pokemon
        .item()
        .is_some_and(|item| battle.patch.items[item.as_str()].is_choice == Some(true))
        && !battle.ignoring_item(user)
        && pokemon.volatiles().get::<ChoiceLock>().is_none()
}

/// What a Choice item does as it starts, Showdown's `onStart` for each: it ends its
/// holder's lock, silently.
pub(crate) const START: crate::effects::Hook = crate::effects::Hook {
    priority: 0,
    run: |battle, holder| {
        battle.remove_condition(At::Volatile(holder, "choicelock"));
        Ok(())
    },
};

/// What the condition does beyond disabling moves.
pub(crate) const HOOKS: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: None,
    end: None,
    no_copy: true,
    // It has no line of its own.
    visibility: Visibility::Internal,
};

/// The Choice lock's state: the move its holder is locked into, which Showdown keeps
/// as `effectState.move`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ChoiceLock {
    /// The move.
    #[serde(rename = "move")]
    pub move_id: MoveId,
}
