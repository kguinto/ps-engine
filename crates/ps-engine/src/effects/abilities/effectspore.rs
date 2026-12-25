//! Effect Spore: may put to sleep, paralyze or poison an attacker that makes contact
//! with its holder, from one roll.
//!
//! Showdown asks first whether the attacker is immune to powder, as a Grass type is,
//! with `runStatusImmunity`: its types, then the `Immunity` event
//! (`status_immunity.rs`), as Overcoat would answer. If it isn't, it draws
//! `random(100)`: below 11 is sleep, below 21 paralysis, below 30 poison, and the rest
//! nothing. So the roll is a pick of one of the three statuses, or nothing, with those
//! odds (11, 10, 9 and 70 in 100), named after the holder and the attacker:
//! `t3:p2a:effectspore:p1a:result`. Left to the likeliest, it does nothing. The status
//! is then tried as Static's is (`contact_status.rs`): `-status|p1a: Garchomp|slp|[from]
//! ability: Effect Spore|[of] p2a: Amoonguss`.

use std::iter;

use crate::effects::{DamagingHit, Hooks};
use crate::status_immunity::{self, ImmunityTo};
use crate::{AbilityId, Effect, Pick, Question, RollValue, StatusId, TypeName};

pub(super) const HOOKS: Hooks = Hooks {
    damaging_hit: Some(DamagingHit {
        order: None,
        run: |battle, holder, hit, _| {
            let attacker = hit.user;
            if !super::contact_status::makes_contact(hit)
                || battle.fainted(attacker)
                || battle
                    .state
                    .pokemon(attacker)
                    .types()
                    .contains(&TypeName::Grass)
                || status_immunity::made_immune(battle, attacker, ImmunityTo::Powder)?
            {
                return Ok(());
            }
            let ability = Effect::Ability(AbilityId::new("effectspore").expect("an ability"));
            let Some(name) = super::contact_status::roll_name(
                battle,
                holder,
                attacker,
                ability,
                Question::Result,
            ) else {
                return Ok(());
            };
            let status = |status| RollValue::Pick(Pick::Status(status));
            // One entry for each number `random(100)` can give.
            let list: Vec<RollValue> = iter::repeat_n(status(StatusId::Slp), 11)
                .chain(iter::repeat_n(status(StatusId::Par), 10))
                .chain(iter::repeat_n(status(StatusId::Psn), 9))
                .chain(iter::repeat_n(RollValue::Pick(Pick::Nothing), 70))
                .collect();
            if let RollValue::Pick(Pick::Status(status)) = battle.dice.sample(name, &list)? {
                battle.try_set_status(attacker, status, holder, ability)?;
            }
            Ok(())
        },
    }),
    ..Hooks::NONE
};
