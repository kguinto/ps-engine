//! Poison Heal: poison heals its holder instead of hurting it.
//!
//! As poison or toxic poison is about to take its holder's HP at the end of the turn
//! (Showdown's `onDamage`, at priority 1, `hp_loss.rs`), it heals an eighth of its
//! maximum HP instead, at least 1, `-heal|p1a: Gliscor|93/150 tox|[from] ability: Poison
//! Heal`, and lets none of the damage through, with no line. At full HP it heals nothing
//! and says nothing. Toxic poison still counts up.

use crate::arithmetic::hp_share;
use crate::effects::{Damage, Hooks};
use crate::hp_loss::DamageCause;
use crate::{AbilityId, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    damage: Some(Damage {
        priority: 1,
        run: |battle, holder, amount, cause, _| {
            let DamageCause::Effect(Effect::Condition(id)) = cause else {
                return Ok(Some(amount));
            };
            if !matches!(id.as_str(), "psn" | "tox") {
                return Ok(Some(amount));
            }
            let max = u32::from(battle.state.pokemon(holder).stats().hp);
            let ability = Effect::Ability(AbilityId::new("poisonheal").expect("an ability"));
            battle.heal(holder, hp_share(max, 1, 8), (ability, holder))?;
            Ok(None)
        },
    }),
    ..Hooks::NONE
};
