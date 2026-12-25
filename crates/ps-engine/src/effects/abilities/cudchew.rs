//! Cud Chew: its holder eats a berry it ate a second time, at the end of the next turn.
//!
//! As its holder eats a berry (Showdown's `onEatItem`, `held_items.rs`), it keeps the
//! berry in its state (`ability_state.berry`) and counts 2 ends of turn
//! (`ability_state.counter`), or 1 if the berry was eaten at the end of a turn, when
//! Showdown has no action left in its queue, so it's eaten again at the end of the next
//! turn either way. A berry its holder took from another with Bug Bite or Pluck isn't
//! kept. A berry Showdown makes its holder eat by itself, as Fling does, is.
//!
//! At the end of each turn (`onResidual`, order 28 and sub-order 2, `end_of_turn.rs`),
//! if it keeps a berry and its holder has HP left, it counts down, and once it reaches
//! 0 it says `-activate|p1a: Farigiraf|ability: Cud Chew` and `-enditem|p1a:
//! Farigiraf|Sitrus Berry|[eat]`, then the holder eats it again
//! ([`Battle::eat_berry`](crate::battle::Battle::eat_berry)), as if from nowhere, so
//! a heal names no source, and nothing is asked first or used up. That eating starts
//! the count again, as for any berry, but then the berry is forgotten, as Showdown
//! deletes it afterwards. The state goes as the holder leaves the field or its ability
//! changes.
//!
//! Showdown's queue is also empty as the last Pokémon to come in at the end of a turn
//! does, and as the battle starts; a berry eaten then is counted from 2 here.

use crate::battle::Battle;
use crate::effects::{Eating, Hooks, Residual};
use crate::{AbilityId, Arg, Effect, LineKind, Moment, PokemonId, StepError, Tag};

pub(super) const HOOKS: Hooks = Hooks {
    eat_item: Some(|battle, holder, berry, eating| {
        if battle.patch.items[berry.as_str()].is_berry != Some(true) || eating.stolen {
            return Ok(());
        }
        let ending_turn = matches!(battle.moment, Moment::EndStep(_) | Moment::End);
        battle.update_ability_state(holder, |state| {
            state.berry = Some(berry);
            state.counter = if ending_turn { 1 } else { 2 };
        });
        Ok(())
    }),
    residual: Some(Residual {
        order: 28,
        sub_order: 2,
        run: chew,
    }),
    ..Hooks::NONE
};

fn chew(battle: &mut Battle<'_>, holder: PokemonId) -> Result<(), StepError> {
    let pokemon = battle.state.pokemon(holder);
    let Some(berry) = pokemon.ability_state.berry else {
        return Ok(());
    };
    if pokemon.hp() == 0 {
        return Ok(());
    }
    let counter = pokemon.ability_state.counter.saturating_sub(1);
    battle.update_ability_state(holder, |state| state.counter = counter);
    if counter > 0 {
        return Ok(());
    }
    let cud_chew = Effect::Ability(AbilityId::new("cudchew").expect("an ability"));
    battle.add_activate(holder, Arg::Effect(cud_chew));
    let args = vec![
        battle.pokemon_arg(holder),
        Arg::Effect(Effect::Item(berry)),
        Arg::Tag(Tag::Eat, None),
    ];
    battle.add(LineKind::EndItem, args);
    let eating = Eating {
        source: holder,
        stolen: false,
    };
    battle.eat_berry(holder, berry, eating)?;
    battle.update_ability_state(holder, |state| {
        state.berry = None;
        state.counter = 0;
    });
    Ok(())
}
