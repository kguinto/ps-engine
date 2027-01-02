//! Trick, and Switcheroo, whose code is the same: its user and its target swap items, or
//! one gives its item to the other if only one has one (`item_transfer.rs`).
//!
//! A target with Sticky Hold is immune, `-immune|p2a: Muk`, as its `onTryImmunity` asks,
//! even against Mold Breaker, as Showdown checks the ability without asking whether the
//! move ignores it. Otherwise it takes the target's item for the user, then the user's
//! own, each asking the holder's effects first, as a Mega Stone says no to being taken
//! from a Pokémon that could Mega Evolve with it. It fails, with both items put back, if
//! either is kept, if neither has an item, or if either item won't go to its new holder,
//! as a Mega Stone won't to a Pokémon that could Mega Evolve with it.
//!
//! Otherwise it says `-activate|p1a: Gardevoir|move: Trick|[of] p2a: Snorlax`, for
//! Switcheroo too, then gives the target the user's item, `-item|p2a: Snorlax|Choice
//! Scarf|[from] move: Trick`, or says the target lost its own, `-enditem|p2a:
//! Snorlax|Leftovers|[silent]|[from] move: Trick`, then the same for the user. These
//! lines name the move used, so Switcheroo's say `[from] move: Switcheroo`. Each item
//! given starts on its new holder as it would as it came in, so a Choice item ends its
//! new holder's choice lock.

use super::MoveHooks;
use crate::battle::Battle;
use crate::effects::Hooks;
use crate::item_transfer::Taken;
use crate::moves::HitOutcome;
use crate::{Arg, Effect, ItemId, LineKind, MoveId, PokemonId, StepError, Tag};

pub(super) const TRICK: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, target| swap(battle, user, target, "trick").map(HitOutcome::from),
};

pub(super) const SWITCHEROO: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, target| swap(battle, user, target, "switcheroo").map(HitOutcome::from),
};

/// What it does at the moments the event runner runs: its `onTryImmunity`.
pub(super) const EVENTS: Hooks = Hooks {
    try_immunity: Some(|battle, target, _| Ok(!battle.ability_works(target, "stickyhold"))),
    ..Hooks::NONE
};

fn swap(
    battle: &mut Battle<'_>,
    user: PokemonId,
    target: PokemonId,
    id: &str,
) -> Result<bool, StepError> {
    let yours = battle.take_item(target, user)?;
    let mine = battle.take_item(user, user)?;
    let fails = matches!(
        (yours, mine),
        (Taken::Kept, _) | (_, Taken::Kept) | (Taken::Nothing, Taken::Nothing)
    );
    let (your_item, my_item) = (taken(yours), taken(mine));
    // Showdown asks the user's item first, and the target's only if the user's goes.
    let goes = !fails
        && lets_go(battle, my_item, target, user)?
        && lets_go(battle, your_item, user, target)?;
    if !goes {
        for (holder, item) in [(target, your_item), (user, my_item)] {
            if let Some(item) = item {
                battle.put_item_back(holder, item);
            }
        }
        return Ok(false);
    }
    let trick = MoveId::new("trick").expect("a move");
    let args = vec![
        battle.pokemon_arg(user),
        Arg::Effect(Effect::Move(trick)),
        Arg::of(battle.pokemon_arg(target)),
    ];
    battle.add(LineKind::Activate, args);
    let cause = Effect::Move(MoveId::new(id).expect("a move"));
    give(battle, target, my_item, your_item, cause)?;
    give(battle, user, your_item, my_item, cause)?;
    Ok(true)
}

fn taken(taken: Taken) -> Option<ItemId> {
    match taken {
        Taken::Took(item) => Some(item),
        Taken::Nothing | Taken::Kept => None,
    }
}

/// Whether an item taken, if any, lets itself go to `receiver`.
fn lets_go(
    battle: &mut Battle<'_>,
    item: Option<ItemId>,
    receiver: PokemonId,
    giver: PokemonId,
) -> Result<bool, StepError> {
    match item {
        Some(item) => battle.item_lets_go(item, receiver, giver),
        None => Ok(true),
    }
}

/// Gives `holder` the item it gets, if any, and says so, or says it lost its own.
fn give(
    battle: &mut Battle<'_>,
    holder: PokemonId,
    gets: Option<ItemId>,
    loses: Option<ItemId>,
    cause: Effect,
) -> Result<(), StepError> {
    if let Some(item) = gets {
        battle.set_item(holder, item)?;
        let args = vec![
            battle.pokemon_arg(holder),
            Arg::Effect(Effect::Item(item)),
            Arg::from_effect(cause),
        ];
        battle.add(LineKind::Item, args);
    } else if let Some(item) = loses {
        let args = vec![
            battle.pokemon_arg(holder),
            Arg::Effect(Effect::Item(item)),
            Arg::Tag(Tag::Silent, None),
            Arg::from_effect(cause),
        ];
        battle.add(LineKind::EndItem, args);
    }
    Ok(())
}
