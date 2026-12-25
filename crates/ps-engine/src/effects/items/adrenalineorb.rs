//! Adrenaline Orb: used up to raise its holder's Speed by one stage after Intimidate.
//!
//! Showdown's `onAfterBoost` (`stat_changes.rs`) uses it after Intimidate's change,
//! even when an effect such as Clear Body kept the drop out, but not when the holder's
//! Attack was already as low as it goes, so Intimidate's change to it was 0, nor when
//! its Speed is at +6 already. The item's `-enditem` line comes first, then the raise
//! from its data, naming it, then it's gone, as any item used up (`held_items.rs`).

use crate::effects::Hooks;
use crate::{AbilityId, BoostStat, Effect, ItemId};

pub(super) const HOOKS: Hooks = Hooks {
    after_boost: Some(|battle, holder, attempt| {
        let intimidate = Effect::Ability(AbilityId::new("intimidate").expect("an ability"));
        let atk_unmoved = attempt
            .changes
            .iter()
            .any(|&(stat, change)| stat == BoostStat::Atk && change == 0);
        let fastest = battle.state.pokemon(holder).boosts().spe == 6;
        if attempt.effect != intimidate || atk_unmoved || fastest {
            return Ok(());
        }
        if !battle.use_item(holder) {
            return Ok(());
        }
        let id = ItemId::new("adrenalineorb").expect("an item");
        let changes = battle.patch.items[id.as_str()]
            .boosts
            .as_ref()
            .map(|table| crate::moves::changes(table, id.as_str()))
            .unwrap_or_default();
        battle.boost(holder, &changes, Some(holder), Effect::Item(id), false)?;
        battle.use_up_item(holder)
    }),
    ..Hooks::NONE
};
