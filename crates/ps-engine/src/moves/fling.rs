//! Fling: its user throws its held item at the target, with a power that depends on the
//! item, and loses the item.
//!
//! Everything is decided as the move gets ready to hit (its `onPrepareHit`,
//! `prepare_hit.rs`), before it's known whether it reaches the target. It fails, with
//! `-fail` and `[still]`, if its user ignores its item (Klutz), holds none, holds one that
//! won't let itself be taken from it (its own Mega Stone, `effects/items/megastones.rs`),
//! or one with nothing to throw (a gem). Otherwise the power is the item's: a berry's is
//! 10, a Mega Stone's 80, as Showdown's item loader gives them, and any other's comes
//! from its data. A Flame Orb, Toxic Orb, Light Ball or Poison Barb adds a side effect
//! that gives its status, and a King's Rock one that makes the target flinch, with no
//! chance of its own but still rolled after every other (`side_effects.rs`), so a King's
//! Rock flung gets its holder's own chance to flinch too. A berry is eaten by the target
//! once it's hit, and a White Herb or a Mental Herb does to the target what it does to its
//! holder (`effects/items/whiteherb.rs`, `effects/items/mentalherb.rs`), in place of the
//! move's `onHit`, so not behind a substitute. The target eats the berry with no
//! `TryEatItem`, as Bug Bite's user does ([`Battle::eat_berry`]), naming the user as the
//! source of the eating, so a Sitrus Berry's heal says `[of] p1a: …`. A user with Cud
//! Chew notes a berry it throws (one `EatItem` call, to its ability alone), and eats it at
//! the end of the next turn.
//!
//! Then the user gets the `fling` condition, which holds the item until the next check
//! for effects waiting to act (`Update`, `effects/update.rs`), after the hit, so the item
//! still counts in the damage: a Choice Band strengthens the throw, and a Life Orb too,
//! but it's gone before its recoil. If the move misses or is blocked, the item is lost all
//! the same, after the move. Then the condition takes the item away, as if it were used
//! up, though a user with no HP left keeps it, and makes it the last item its user used,
//! this turn (`item_history.rs`), saying `-enditem|p1a: …|King's Rock|[from] move:
//! Fling`, and tells its user's effects and its allies' it's gone (`AfterUseItem`), as
//! Unburden starts. It then ends.
//!
//! It also holds the state struct [`Fling`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps: the item thrown, which Showdown keeps
//! in the move's own code.

use std::borrow::Cow;

use ps_data::{SecondaryEffect, StatusId};
use serde::{Deserialize, Serialize};

use super::{AttackHooks, Usable};
use crate::battle::Battle;
use crate::conditions::{At, ConditionHooks, Volatile};
use crate::effects::{self, Eating, Hook, Hooks};
use crate::trace::Bearer;
use crate::{
    AbilityId, Arg, Effect, Handler, ItemId, LineKind, MoveId, PokemonId, StepError, Visibility,
};

pub(super) const HOOKS: AttackHooks = AttackHooks {
    power: Some(|battle, hit| {
        let item = thrown(battle, hit.user).ok_or_else(|| gone("its power"))?;
        power(battle, item).ok_or_else(|| gone("its power"))
    }),
    hit: Some(hit),
    ..AttackHooks::NONE
};

/// What the condition does beyond holding the item: it lasts until it's thrown.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: None,
    end: None,
    no_copy: false,
    visibility: Visibility::Log,
};

/// What the condition does when Showdown checks for effects waiting to act: it takes the
/// item away (`onUpdate`).
pub(crate) const EVENTS: Hooks = Hooks {
    update: Some(Hook {
        priority: 0,
        run: lose_item,
    }),
    ..Hooks::NONE
};

/// The `fling` condition's state: the item its holder is throwing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Fling {
    /// The item thrown.
    pub item: ItemId,
}

/// The move, whose condition is named after it.
pub(crate) fn id() -> MoveId {
    MoveId::new("fling").expect("Fling is a move")
}

/// Fling's `onPrepareHit`: whether it can throw its user's item, and if so, what the
/// throw does.
///
/// # Errors
///
/// If the item's own check that it can be taken, or Cud Chew's note of a berry, returns
/// one.
pub(super) fn prepare_hit(
    battle: &mut Battle<'_>,
    user: PokemonId,
    usable: &mut Usable,
    _: Option<PokemonId>,
    _: u8,
) -> Result<bool, StepError> {
    // Showdown's `ignoringItem(true)`, which gives the same answer here.
    if battle.ignoring_item(user) {
        return Ok(false);
    }
    let Some(item) = battle.state.pokemon(user).item() else {
        return Ok(false);
    };
    if !battle.item_lets_go(item, user, user)? {
        return Ok(false);
    }
    if power(battle, item).is_none() {
        return Ok(false);
    }
    let data = battle.patch.items[item.as_str()];
    if data.is_berry == Some(true) {
        if battle.has_ability(user, "cudchew") {
            note_berry(battle, user, item)?;
        }
    } else if !has_effect(item)
        && let Some(fling) = &data.fling
    {
        if let Some(status) = fling.status {
            usable
                .added_secondaries
                .push(side_effect(Some(status), None));
        } else if let Some(volatile) = &fling.volatile_status {
            usable
                .added_secondaries
                .push(side_effect(None, Some(volatile.clone())));
        }
        if !usable.added_secondaries.is_empty()
            && let Some(active) = &mut battle.active_move
        {
            active.secondaries_added = true;
        }
    }
    if thrown(battle, user).is_none() {
        battle.start_volatile(user, Volatile::Fling(Fling { item }), None);
    }
    Ok(true)
}

/// The item a Pokémon is throwing, while it has the condition.
fn thrown(battle: &Battle<'_>, user: PokemonId) -> Option<ItemId> {
    let fling = battle.state.pokemon(user).volatiles().get::<Fling>()?;
    Some(fling.item)
}

/// The power of an item thrown, or `None` if it can't be: 10 for a berry and 80 for a
/// Mega Stone, as Showdown's item loader gives them whatever their data says, and its
/// data's otherwise.
fn power(battle: &Battle<'_>, item: ItemId) -> Option<u32> {
    let data = battle.patch.items[item.as_str()];
    if data.mega_stone.is_some() {
        Some(80)
    } else if data.is_berry == Some(true) {
        Some(10)
    } else {
        data.fling.as_ref().map(|fling| fling.base_power)
    }
}

/// Whether an item does something of its own to the target when thrown, as Showdown's
/// `fling.effect`, which ps-data leaves out.
fn has_effect(item: ItemId) -> bool {
    matches!(item.as_str(), "whiteherb" | "mentalherb")
}

/// A side effect the throw adds, with no chance of its own.
fn side_effect(status: Option<StatusId>, volatile_status: Option<String>) -> SecondaryEffect {
    SecondaryEffect {
        chance: None,
        volatile_status,
        boosts: None,
        status,
        side_condition: None,
        slot_condition: None,
        pseudo_weather: None,
        terrain: None,
        weather: None,
        self_: None,
        handlers: None,
    }
}

/// Cud Chew notes a berry its holder throws, as if it had eaten it: Showdown's
/// `singleEvent('EatItem')` to the ability alone, with the user as the source.
fn note_berry(battle: &mut Battle<'_>, user: PokemonId, berry: ItemId) -> Result<(), StepError> {
    let cud_chew = AbilityId::new("cudchew").expect("Cud Chew is an ability");
    let Some(eat_item) = effects::ability(cud_chew).and_then(|hooks| hooks.eat_item) else {
        return Ok(());
    };
    let eating = Eating {
        source: user,
        stolen: false,
    };
    let effect = Effect::Ability(cud_chew);
    battle.run_single_event(effect, Bearer::Pokemon(user), Handler::EatItem, |battle| {
        eat_item(battle, user, berry, eating)
    })
}

/// What the throw does to its target once it's hit, in place of the move's `onHit`: the
/// target eats a berry, and a White Herb or Mental Herb acts on it.
fn hit(battle: &mut Battle<'_>, user: PokemonId, target: PokemonId) -> Result<(), StepError> {
    let item = thrown(battle, user).ok_or_else(|| gone("what it does"))?;
    if battle.patch.items[item.as_str()].is_berry == Some(true) {
        let eating = Eating {
            source: user,
            stolen: false,
        };
        return battle.eat_berry(target, item, eating);
    }
    match item.as_str() {
        "whiteherb" => effects::white_herb_flung_at(battle, target),
        "mentalherb" => effects::mental_herb_flung_at(battle, target),
        _ => {}
    }
    Ok(())
}

/// The condition's `onUpdate`: takes its holder's item away and ends.
fn lose_item(battle: &mut Battle<'_>, holder: PokemonId) -> Result<(), StepError> {
    // Showdown takes whatever its holder holds now, which can only be the item thrown.
    let Some(item) = battle.state.pokemon(holder).item() else {
        return Err(gone("taking it away"));
    };
    // As Showdown's `setItem('')`, which does nothing to a Pokémon with no HP left.
    if battle.state.pokemon(holder).hp() > 0 && battle.state.position(holder).is_some() {
        battle.write_item_used_up(holder, item);
        battle.forget_item_order(holder);
    }
    battle.update_item_history(holder, |history| {
        history.last = Some(item);
        history.used_this_turn = true;
    });
    let args = vec![
        battle.pokemon_arg(holder),
        Arg::Effect(Effect::Item(item)),
        Arg::from_effect(Effect::Move(id())),
    ];
    battle.add(LineKind::EndItem, args);
    battle.after_use_item(holder, item)?;
    battle.end_condition(At::Volatile(holder, "fling"));
    Ok(())
}

/// The error for a thrown item gone before the throw is done, which no ported effect can
/// make happen: Showdown would throw nothing. No Champions battle reaches it: between
/// the `onPrepareHit` and the `fling` condition's `onUpdate` after the hit, nothing takes
/// or swaps the user's item. Knock Off, Thief and Trick need a move of their own, and
/// Pickpocket and Symbiosis act only after that update (`AfterMoveSecondary`,
/// `AfterUseItem`).
fn gone(during: &str) -> StepError {
    StepError::Unported(Cow::Owned(format!(
        "move: Fling, with its item gone before {during}"
    )))
}
