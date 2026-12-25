//! Cheek Pouch: whenever its holder eats a berry, it heals a third of its maximum HP,
//! rounded down, after what the berry itself does.
//!
//! Showdown's `onEatItem` (`held_items.rs`), so it heals for a berry its holder eats in
//! any way: its own, one it took with Bug Bite or Pluck, or one Teatime or Stuff Cheeks
//! made it eat. The heal, `-heal|p1a: Diggersby|…|[from] ability: Cheek Pouch`, names the
//! source of the eating with `[of]` if that isn't the holder ([`Eating::source`]): the
//! attacker, for a berry that halves its hit. Like any heal, it does nothing at full HP.
//!
//! [`Eating::source`]: crate::effects::Eating::source

use crate::effects::Hooks;
use crate::{AbilityId, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    eat_item: Some(|battle, holder, _, eating| {
        let third = u32::from(battle.state.pokemon(holder).stats().hp) / 3;
        let cheek_pouch = Effect::Ability(AbilityId::new("cheekpouch").expect("an ability"));
        battle.heal(holder, third, (cheek_pouch, eating.source))?;
        Ok(())
    }),
    ..Hooks::NONE
};
