//! Sticky Hold: no one else can take its holder's item while it has HP left
//! (`item_transfer.rs`), nor can Knock Off knock it off, and it says so:
//! `-activate|p2a: Muk|ability: Sticky Hold`. A move that ignores abilities, as Mold
//! Breaker's do, takes the item anyway, as the ability is breakable.
//!
//! Knock Off takes the item with its holder as the taker, as Showdown's does, so the
//! ability tells it by the move being used (`broken_abilities.rs`'s active move), as
//! Showdown checks `activeMove.id`. Trick and Switcheroo check for the ability
//! themselves, before they hit (`moves/trick.rs`). Showdown also lets a Sticky Barb go,
//! which Champions doesn't have.

use crate::effects::Hooks;
use crate::moves::knockoff;
use crate::{AbilityId, Arg, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    take_item: Some(|battle, _, holder, taker| {
        if battle.state.pokemon(holder).hp() == 0 {
            return Ok(true);
        }
        let knocked_off = battle
            .active_move
            .is_some_and(|active| knockoff::is(active.id));
        if taker == holder && !knocked_off {
            return Ok(true);
        }
        let sticky_hold = AbilityId::new("stickyhold").expect("an ability");
        battle.add_activate(holder, Arg::Effect(Effect::Ability(sticky_hold)));
        Ok(false)
    }),
    ..Hooks::NONE
};
