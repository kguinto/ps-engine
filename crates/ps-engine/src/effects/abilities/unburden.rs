//! Unburden: once its holder loses its item, used up, eaten, popped or taken, its Speed
//! doubles for as long as it holds nothing.
//!
//! Losing the item starts the `unburden` condition on its holder, silently: Showdown's
//! `onAfterUseItem` (`held_items.rs`) and `onTakeItem` (`item_transfer.rs`). It starts
//! as the item is asked to be taken, before anything else says no, so a holder that
//! keeps its item has it too, and it does nothing then. The condition doubles its
//! holder's Speed while it has no item (`speed.rs`), so getting an item back, as from
//! Trick, stops it until the item goes again. Losing the ability ends it (`onEnd`,
//! `ability_end.rs`), and so does leaving the field. Showdown doesn't mark the condition
//! `noCopy`, so Baton Pass passes it on, and the Pokémon that comes in has its Speed
//! doubled while it holds nothing, whatever its ability, unless its ability is
//! suppressed (`suppressed_abilities.rs`), as by Gastro Acid passed on with it.
//!
//! It also holds the state struct [`Unburden`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use serde::{Deserialize, Serialize};

use crate::PokemonId;
use crate::Visibility;
use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::conditions::{At, ConditionHooks, Volatile};
use crate::effects::{AfterUseItem, Hooks};
use crate::speed::ModifySpe;

pub(super) const HOOKS: Hooks = Hooks {
    after_use_item: Some(AfterUseItem {
        priority: 0,
        run: |battle, holder, _| {
            start(battle, holder);
            Ok(())
        },
    }),
    take_item: Some(|battle, _, holder, _| {
        start(battle, holder);
        Ok(true)
    }),
    end: Some(|battle, holder, _| {
        battle.remove_condition(At::Volatile(holder, "unburden"));
        Ok(())
    }),
    ..Hooks::NONE
};

/// What the condition does beyond doubling Speed: it lasts until its holder leaves, says
/// nothing, and Baton Pass passes it on.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: None,
    end: None,
    no_copy: false,
    visibility: Visibility::Internal,
};

/// What the condition does to its holder's Speed: doubles it while it holds nothing and
/// its ability isn't suppressed.
pub(crate) const EVENTS: Hooks = Hooks {
    modify_spe: Some(ModifySpe {
        priority: 0,
        run: |battle, holder, speed| {
            if battle.state.pokemon(holder).item().is_none() && !battle.ability_suppressed(holder) {
                speed.chain(Modifier::DOUBLE);
            }
        },
    }),
    ..Hooks::NONE
};

/// Starts the condition on its holder, as Showdown's `addVolatile`, unless it has it or
/// has fainted.
fn start(battle: &mut Battle<'_>, holder: PokemonId) {
    let pokemon = battle.state.pokemon(holder);
    if pokemon.hp() == 0 || pokemon.volatiles().get::<Unburden>().is_some() {
        return;
    }
    battle.start_volatile(holder, Volatile::Unburden(Unburden {}), None);
}

/// Unburden's condition's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Unburden {}
