//! Mental Herb: used up to end the conditions that keep its holder from choosing its
//! moves freely.
//!
//! Whenever Showdown checks for waiting effects (`onUpdate`), if its holder has any of
//! infatuation, Taunt, Encore, Torment, Disable or Heal Block, it's used up: `-enditem`,
//! then, as Showdown's `useItem` does, it's taken away and its holder's allies are told
//! (Symbiosis may give it another item). Only then does it end all of those conditions
//! its holder has, in that order, each with its own end line, such as `-end|p1a:
//! Snorlax|move: Taunt`. Of those conditions only Taunt, Torment and Disable are ported;
//! nothing can start the others. Showdown writes infatuation's end line itself,
//! `-end|p1a: Snorlax|move: Attract|[from] item: Mental Herb`, which is left for when
//! Attract is ported.
//!
//! Flung by Fling, it ends them on the target; that's Fling's to port.

use crate::conditions::At;
use crate::effects::{Hook, Hooks};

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
            let volatiles = battle.state.pokemon(holder).volatiles();
            if !CONDITIONS.iter().any(|id| volatiles.contains(id)) || !battle.use_item(holder) {
                return Ok(());
            }
            battle.use_up_item(holder)?;
            for id in CONDITIONS {
                battle.end_condition(At::Volatile(holder, id));
            }
            Ok(())
        },
    }),
    ..Hooks::NONE
};
