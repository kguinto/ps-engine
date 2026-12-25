//! Rough Skin: hurts an attacker that makes contact with its holder by an eighth of the
//! attacker's maximum HP.

use crate::arithmetic::hp_share;
use crate::effects::{DamagingHit, Hooks};
use ps_data::MoveFlag;

use crate::{AbilityId, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    damaging_hit: Some(DamagingHit {
        order: Some(1),
        run: |battle, holder, hit, _| {
            // Protective Pads would stop it, but no item that does is ported.
            if !hit.usable.data.flags.contains(&MoveFlag::Contact) {
                return Ok(());
            }
            let max = battle.state.pokemon(hit.user).stats().hp;
            let effect = Effect::Ability(AbilityId::new("roughskin").expect("an ability"));
            battle.damage_by(hit.user, hp_share(max, 1, 8), effect, holder)?;
            Ok(())
        },
    }),
    ..Hooks::NONE
};
