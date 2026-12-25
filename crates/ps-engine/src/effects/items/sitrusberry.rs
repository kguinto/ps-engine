//! Sitrus Berry: eaten once its holder is down to half its HP or less, to heal a quarter
//! of its maximum HP, rounded down. Showdown checks whenever it checks for waiting
//! effects (`Update`): after each action, and after each hit of an attack, so it can be
//! eaten between the hits of a multi-hit move.
//!
//! Before it's eaten, it asks whether it could heal (`onTryEatItem`, which runs the
//! `TryHeal` event, `try_heal.rs`), and isn't eaten if not; no ported effect stops
//! healing. Its healing is its own effect as it's eaten (`onEat`), run by
//! [`Battle::eat_berry`](crate::battle::Battle::eat_berry), which names the source of the
//! eating with `[of]` if it isn't the eater, as when Teatime makes it eat.

use crate::battle::Battle;
use crate::effects::{Hook, Hooks, TryEatItem};
use crate::{Effect, ItemId, PokemonId, StepError};

pub(super) const HOOKS: Hooks = Hooks {
    update: Some(Hook {
        priority: 0,
        run: check,
    }),
    try_eat_item: Some(TryEatItem {
        priority: 0,
        run: |battle, _, holder, _| {
            // Showdown asks for a quarter in floating point, which is never 0, so only a
            // handler that stops healing could make it falsy.
            let quarter = (u32::from(battle.state.pokemon(holder).stats().hp) / 4).max(1);
            Ok(battle.try_heal(holder, None, berry().into(), quarter)? > 0)
        },
    }),
    eat: Some(|battle, holder, _, eating| {
        let quarter = u32::from(battle.state.pokemon(holder).stats().hp) / 4;
        battle.heal(holder, quarter, (berry(), eating.source))?;
        Ok(())
    }),
    ..Hooks::NONE
};

fn berry() -> Effect {
    Effect::Item(ItemId::new("sitrusberry").expect("an item"))
}

fn check(battle: &mut Battle<'_>, holder: PokemonId) -> Result<(), StepError> {
    let pokemon = battle.state.pokemon(holder);
    let max = u32::from(pokemon.stats().hp);
    // Showdown: hp <= maxhp / 2, in floating point.
    if u32::from(pokemon.hp()) * 2 <= max {
        battle.eat_item(holder, holder)?;
    }
    Ok(())
}
