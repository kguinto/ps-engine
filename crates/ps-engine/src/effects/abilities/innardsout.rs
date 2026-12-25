//! Innards Out: an attack that knocks its holder out hurts the attacker by as much HP as
//! the holder lost to that hit.
//!
//! Showdown adds the HP that the attack's earlier hits took from all their targets
//! (`totalDamage`), so the last hit of a multi-hit move that knocks the holder out hurts
//! the attacker by the HP of every hit, unless the move is Dragon Darts hitting each of
//! two targets once. Its order among the effects that react to a hit is 1, beside Rough
//! Skin's. An attacker that has left the field, as a Future Sight user can have, isn't
//! hurt.

use crate::effects::{DamagingHit, Hooks};
use crate::{AbilityId, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    damaging_hit: Some(DamagingHit {
        order: Some(1),
        run: |battle, holder, hit, amount| {
            if battle.state.pokemon(holder).hp() > 0 {
                return Ok(());
            }
            let earlier = if hit.smart { 0 } else { hit.earlier_damage };
            let effect = Effect::Ability(AbilityId::new("innardsout").expect("an ability"));
            battle.damage_by(hit.user, amount + earlier, effect, holder)?;
            Ok(())
        },
    }),
    ..Hooks::NONE
};
