//! Oran Berry: eaten once its holder is down to half its HP or less, to heal 10 HP.
//!
//! It works as Sitrus Berry does (`sitrusberry.rs`), checking whenever Showdown checks
//! for waiting effects (`Update`) and asking first whether its holder could heal
//! (`onTryEatItem`, the `TryHeal` event, `try_heal.rs`), but heals a fixed 10 HP, which
//! Ripen doubles. Its healing is its own effect as it's eaten (`onEat`), run by
//! [`Battle::eat_berry`](crate::battle::Battle::eat_berry), which names the source of the
//! eating with `[of]` if it isn't the eater.

use crate::battle::Battle;
use crate::effects::{Hook, Hooks, TryEatItem};
use crate::{Effect, ItemId, PokemonId, StepError};

/// How much it heals.
const HEALS: u32 = 10;

pub(super) const HOOKS: Hooks = Hooks {
    update: Some(Hook {
        priority: 0,
        run: check,
    }),
    try_eat_item: Some(TryEatItem {
        priority: 0,
        run: |battle, _, holder, _| Ok(battle.try_heal(holder, None, berry().into(), HEALS)? > 0),
    }),
    eat: Some(|battle, holder, _, eating| {
        battle.heal(holder, HEALS, (berry(), eating.source))?;
        Ok(())
    }),
    ..Hooks::NONE
};

fn berry() -> Effect {
    Effect::Item(ItemId::new("oranberry").expect("an item"))
}

fn check(battle: &mut Battle<'_>, holder: PokemonId) -> Result<(), StepError> {
    let pokemon = battle.state.pokemon(holder);
    // Showdown: hp <= maxhp / 2, in floating point.
    if u32::from(pokemon.hp()) * 2 <= u32::from(pokemon.stats().hp) {
        battle.eat_item(holder, holder)?;
    }
    Ok(())
}
