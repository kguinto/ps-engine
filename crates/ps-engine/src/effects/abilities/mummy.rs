//! Mummy: an attacker that makes contact with its holder and hurts it takes Mummy as its
//! ability (`ability_change.rs`).
//!
//! Showdown's `onDamagingHit`, with no order, so after Rough Skin's and Rocky Helmet's:
//! an attacker they knocked out keeps its ability, as a Pokémon with no HP left can't
//! be given one. It says `-activate|p1a: Cofagrigus|ability: Mummy|p2a:
//! Machamp|[ability] Guts`. Nothing happens to an attacker that has Mummy already or an
//! ability that can't be suppressed.

use ps_data::AbilityFlag;

use crate::effects::{DamagingHit, Hooks};
use crate::{AbilityId, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    damaging_hit: Some(DamagingHit {
        order: None,
        run: |battle, holder, hit, _| {
            let mummy = AbilityId::new("mummy").expect("an ability");
            let theirs = battle.state.pokemon(hit.user).ability();
            if theirs == mummy || battle.ability_has(theirs, AbilityFlag::Cantsuppress) {
                return Ok(());
            }
            // Protective Pads would stop it, but no item that does is ported.
            if hit.usable.contact {
                battle.set_ability(hit.user, mummy, Some(holder), Effect::Ability(mummy))?;
            }
            Ok(())
        },
    }),
    ..Hooks::NONE
};
