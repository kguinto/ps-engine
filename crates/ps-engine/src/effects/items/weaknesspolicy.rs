//! Weakness Policy: used up to raise its holder's Attack and Special Attack by two
//! stages each when a super-effective attack hurts it.
//!
//! Showdown asks the hit's type effectiveness as the damage calculation found it
//! (`typeMod`), which an attack that works out its own damage never sets: a one-hit
//! knockout move, one that does fixed damage such as Seismic Toss, or one with its own
//! way such as Super Fang. Those never set it off. The engine works the effectiveness
//! out again (`damage/effectiveness.rs`), which gives the same, as nothing it depends on
//! has changed since the damage calculation. A holder knocked out by the hit can't
//! use it. The item's `-enditem` line comes first, then the raises from its data, each
//! naming it: `-boost|p2a: Dragonite|atk|2|[from] item: Weakness Policy`, then it's
//! gone, as any item used up (`held_items.rs`).

use crate::effects::{DamagingHit, Hooks};
use crate::{Effect, ItemId};

pub(super) const HOOKS: Hooks = Hooks {
    damaging_hit: Some(DamagingHit {
        order: None,
        run: |battle, holder, hit, _| {
            let data = hit.usable.data;
            let own_damage = data.ohko.is_some()
                || data.damage.is_some()
                || hit
                    .usable
                    .attack
                    .is_some_and(|hooks| hooks.damage.is_some());
            if own_damage || crate::damage::effectiveness(battle, hit)? <= 0 {
                return Ok(());
            }
            if !battle.use_item(holder) {
                return Ok(());
            }
            let id = ItemId::new("weaknesspolicy").expect("an item");
            let changes = battle.patch.items[id.as_str()]
                .boosts
                .as_ref()
                .map(|table| crate::moves::changes(table, id.as_str()))
                .unwrap_or_default();
            battle.boost(holder, &changes, Some(holder), Effect::Item(id), false)?;
            battle.use_up_item(holder)
        },
    }),
    ..Hooks::NONE
};
