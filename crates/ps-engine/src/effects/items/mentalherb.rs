//! Mental Herb: used up to end the conditions that keep its holder from choosing its
//! moves freely.
//!
//! Whenever Showdown checks for waiting effects (`onUpdate`), if its holder has any of
//! infatuation, Taunt, Encore, Torment, Disable or Heal Block, it's used up: `-enditem`,
//! then, as Showdown's `useItem` does, it's taken away and its holder's allies are told
//! (Symbiosis may give it another item). Only then does it end all of those conditions
//! its holder has, in that order, each with its own end line, such as `-end|p1a:
//! Snorlax|move: Taunt`. Infatuation's own end line is silent, so Showdown writes
//! another after it: `-end|p1a: Snorlax|move: Attract|[from] item: Mental Herb`. Of those
//! conditions, Encore and Heal Block aren't ported; nothing can start them.
//!
//! Flung by Fling, it ends them on the target in the same way, without being used up
//! ([`flung_at`]).

use crate::battle::Battle;
use crate::conditions::At;
use crate::effects::{Hook, Hooks};
use crate::{Arg, Effect, ItemId, LineKind, MoveId, PokemonId};

/// The conditions it ends, by Showdown's id, in Showdown's order.
const CONDITIONS: [&str; 6] = [
    "attract",
    "taunt",
    "encore",
    "torment",
    "disable",
    "healblock",
];

pub(super) const HOOKS: Hooks = Hooks {
    update: Some(Hook {
        priority: 0,
        run: |battle, holder| {
            if !held_back(battle, holder) || !battle.use_item(holder) {
                return Ok(());
            }
            battle.use_up_item(holder)?;
            end_all(battle, holder);
            Ok(())
        },
    }),
    ..Hooks::NONE
};

/// What a Mental Herb flung at a Pokémon does to it, as Showdown's `fling.effect`: ends
/// those conditions on it, as if it held the herb, but uses up nothing
/// (`moves/fling.rs`).
pub(crate) fn flung_at(battle: &mut Battle<'_>, target: PokemonId) {
    if held_back(battle, target) {
        end_all(battle, target);
    }
}

/// Whether a Pokémon has any of the conditions.
fn held_back(battle: &Battle<'_>, pokemon: PokemonId) -> bool {
    let volatiles = battle.state.pokemon(pokemon).volatiles();
    CONDITIONS.iter().any(|id| volatiles.contains(id))
}

/// Ends every one of the conditions a Pokémon has, in order.
fn end_all(battle: &mut Battle<'_>, pokemon: PokemonId) {
    for id in CONDITIONS {
        if battle.end_condition(At::Volatile(pokemon, id)) && id == "attract" {
            let attract = Effect::Move(MoveId::new(id).expect("a move"));
            let herb = Effect::Item(ItemId::new("mentalherb").expect("an item"));
            let args = vec![
                battle.pokemon_arg(pokemon),
                Arg::Effect(attract),
                Arg::from_effect(herb),
            ];
            battle.add(LineKind::VolatileEnd, args);
        }
    }
}
