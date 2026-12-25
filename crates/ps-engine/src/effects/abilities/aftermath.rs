//! Aftermath: hurts an attacker that knocks its holder out with a contact move by a
//! quarter of the attacker's maximum HP.
//!
//! Its order among the effects that react to a hit is 1, beside Rough Skin's. A Damp on
//! the field stops the damage, with no line (`damp.rs`). Protective Pads would stop it,
//! but no item that does is ported.

use ps_data::MoveFlag;

use crate::arithmetic::hp_share;
use crate::effects::{DamagingHit, Hooks};
use crate::{AbilityId, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    damaging_hit: Some(DamagingHit {
        order: Some(1),
        run: |battle, holder, hit, _| {
            let contact = hit.usable.data.flags.contains(&MoveFlag::Contact);
            if battle.state.pokemon(holder).hp() > 0 || !contact {
                return Ok(());
            }
            let max = battle.state.pokemon(hit.user).stats().hp;
            let effect = Effect::Ability(AbilityId::new("aftermath").expect("an ability"));
            battle.damage_by(hit.user, hp_share(max, 1, 4), effect, holder)?;
            Ok(())
        },
    }),
    ..Hooks::NONE
};
