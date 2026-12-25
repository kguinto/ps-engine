//! Rocky Helmet: hurts an attacker that makes contact with its holder by a sixth of the
//! attacker's maximum HP, even once the holder is out of HP.
//!
//! Its order among the effects that react to a hit is 2, after Rough Skin's and the
//! rest at 1: `-damage|p1a: Garchomp|150/183|[from] item: Rocky Helmet|[of] p2a:
//! Ferrothorn`. Protective Pads would stop it, but that item isn't ported.

use ps_data::MoveFlag;

use crate::arithmetic::hp_share;
use crate::effects::{DamagingHit, Hooks};
use crate::{Effect, ItemId};

pub(super) const HOOKS: Hooks = Hooks {
    damaging_hit: Some(DamagingHit {
        order: Some(2),
        run: |battle, holder, hit, _| {
            if !hit.usable.data.flags.contains(&MoveFlag::Contact) {
                return Ok(());
            }
            let max = battle.state.pokemon(hit.user).stats().hp;
            let effect = Effect::Item(ItemId::new("rockyhelmet").expect("an item"));
            battle.damage_by(hit.user, hp_share(max, 1, 6), effect, holder)?;
            Ok(())
        },
    }),
    ..Hooks::NONE
};
