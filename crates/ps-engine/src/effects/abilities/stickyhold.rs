//! Sticky Hold: no one else can take its holder's item while it has HP left
//! (`item_transfer.rs`), and it says so: `-activate|p2a: Muk|ability: Sticky Hold`. A
//! move that ignores abilities, as Mold Breaker's do, takes the item anyway, as the
//! ability is breakable.
//!
//! Trick and Switcheroo check for the ability themselves, before they hit
//! (`moves/trick.rs`). Showdown also lets a Sticky Barb go, and says no to Knock Off
//! when a Pokémon takes its own item; neither comes up in Champions, which has no Sticky
//! Barb, and in which no effect takes its own holder's item during Knock Off.

use crate::effects::Hooks;
use crate::{AbilityId, Arg, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    take_item: Some(|battle, _, holder, taker| {
        if battle.state.pokemon(holder).hp() == 0 || taker == holder {
            return Ok(true);
        }
        let sticky_hold = AbilityId::new("stickyhold").expect("an ability");
        battle.add_activate(holder, Arg::Effect(Effect::Ability(sticky_hold)));
        Ok(false)
    }),
    ..Hooks::NONE
};
