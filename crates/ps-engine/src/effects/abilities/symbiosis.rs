//! Symbiosis: once an ally on the field has used up its item, or had its Air Balloon
//! popped, its holder gives that ally its own item (`held_items.rs`), then says so:
//! `-activate|p2b: Florges|ability: Symbiosis|Air Balloon|[of] p2a: Heatran`. The item
//! starts on the ally first, so an Air Balloon announces itself before that line. It
//! gives nothing to an ally marked to switch out by its move, as by U-turn (Showdown's
//! `switchFlag`), and nothing if the item can't be given (see [`Battle::give_item`]).
//!
//! Showdown runs it for its holder's own item too, as an `Ally` handler covers its
//! holder. Its holder usually has no item left to give then, but if an ally's Symbiosis
//! has just given it one, it takes that item and gives it back to itself: the item
//! starts again (an Air Balloon announces itself again) and it says so, with
//! `[of]` naming itself. Which of the two goes first is settled by speed, and a tie by
//! a roll (`held_items.rs`).

use crate::battle::Battle;
use crate::effects::Hooks;
use crate::{AbilityId, Arg, Effect, LineKind, PokemonId, StepError, Tag};

pub(super) const HOOKS: Hooks = Hooks {
    ally_after_use_item: Some(give),
    ..Hooks::NONE
};

fn give(battle: &mut Battle<'_>, holder: PokemonId, ally: PokemonId) -> Result<(), StepError> {
    let switching = battle
        .switching_out
        .is_some_and(|(pokemon, _)| pokemon == ally);
    if switching {
        return Ok(());
    }
    let Some(item) = battle.state.pokemon(holder).item() else {
        return Ok(());
    };
    if !battle.give_item(holder, ally)? {
        return Ok(());
    }
    let symbiosis = AbilityId::new("symbiosis").expect("an ability");
    let args = vec![
        Arg::Pokemon(battle.pokemon_ref(holder)),
        Arg::Effect(Effect::Ability(symbiosis)),
        Arg::Effect(Effect::Item(item)),
        Arg::Tag(
            Tag::Of,
            Some(Box::new(Arg::Pokemon(battle.pokemon_ref(ally)))),
        ),
    ];
    battle.add(LineKind::Activate, args);
    Ok(())
}
