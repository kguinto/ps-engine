//! Symbiosis: once an ally on the field has used up its item, or had its Air Balloon
//! popped, its holder gives that ally its own item (`held_items.rs`), then says so:
//! `-activate|p2b: Florges|ability: Symbiosis|Air Balloon|[of] p2a: Heatran`. The item
//! starts on the ally first, so an Air Balloon announces itself before that line. It
//! gives nothing to an ally marked to switch out by its move, as by U-turn (Showdown's
//! `switchFlag`), and nothing if the item can't be given (see [`Battle::give_item`]).
//!
//! Showdown runs it for its holder's own item too, as an `Ally` handler covers its
//! holder, but its holder has no item left to give then.

use crate::battle::Battle;
use crate::effects::Hooks;
use crate::{AbilityId, Arg, Effect, LineKind, PokemonId, Tag};

pub(super) const HOOKS: Hooks = Hooks {
    ally_after_use_item: Some(give),
    ..Hooks::NONE
};

fn give(battle: &mut Battle<'_>, holder: PokemonId, ally: PokemonId) {
    let switching = battle
        .switching_out
        .is_some_and(|(pokemon, _)| pokemon == ally);
    if switching || holder == ally {
        return;
    }
    let Some(item) = battle.state.pokemon(holder).item() else {
        return;
    };
    if !battle.give_item(holder, ally) {
        return;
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
}
