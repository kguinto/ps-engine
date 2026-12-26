//! Cute Charm: three times in ten, infatuates an attacker that makes contact with its
//! holder.
//!
//! Whenever a contact move hurts its holder, it rolls, as Flame Body does
//! (`contact_status.rs`), even if the attacker can't be infatuated, and the roll is named
//! the same way: `t3:p2a:cutecharm:p1a:activates`. Then it tries to infatuate the
//! attacker with its holder (`moves/attract.rs`), which fails silently against an
//! attacker of the same gender or with none, or with Oblivious, and otherwise says
//! `-start|p1a: Garchomp|Attract|[from] ability: Cute Charm|[of] p2a: Clefable`.

use super::contact_status::{makes_contact, roll_name};
use crate::effects::{DamagingHit, Hooks};
use crate::moves::attract;
use crate::{AbilityId, Effect, Question};

pub(super) const HOOKS: Hooks = Hooks {
    damaging_hit: Some(DamagingHit {
        order: None,
        run: |battle, holder, hit, _| {
            if !makes_contact(hit) {
                return Ok(());
            }
            let ability = Effect::Ability(AbilityId::new("cutecharm").expect("an ability"));
            let Some(name) = roll_name(battle, holder, hit.user, ability, Question::Activates)
            else {
                return Ok(());
            };
            if battle.dice.chance(name, 3, 10)? {
                attract::try_start(battle, hit.user, holder, ability)?;
            }
            Ok(())
        },
    }),
    ..Hooks::NONE
};
