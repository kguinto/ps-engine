//! Flash Fire: a Fire move aimed at its holder by someone else does nothing to it, and
//! starts a boost of half again to its holder's Fire moves.
//!
//! Taking the move is Showdown's `onTryHit`, before type immunity (`hit_steps.rs`): the
//! first time, it starts the `flashfire` condition on its holder, saying
//! `-start|…|ability: Flash Fire`; once that's there, the holder is immune instead,
//! `-immune|…|[from] ability: Flash Fire`. The condition raises its holder's Attack or
//! Special Attack for a Fire move by half, at priority 5 (`damage.rs`). In Champions it
//! doesn't check that its holder still has Flash Fire, and losing the ability doesn't
//! end it: it lasts while its holder is on the field, and goes, saying nothing, when it
//! leaves. Mold Breaker would ignore the ability, but isn't ported.

use crate::conditions::{ConditionHooks, FlashFire, Volatile};
use crate::effects::Hooks;
use crate::{AbilityId, Arg, Effect, LineKind, Tag, TypeName};

pub(super) const HOOKS: Hooks = Hooks {
    try_hit: Some(|battle, holder, usable, user| {
        if holder == user || usable.data.r#type != TypeName::Fire {
            return Ok(true);
        }
        let flash_fire = Effect::Ability(AbilityId::new("flashfire").expect("an ability"));
        let boosted = battle
            .state
            .pokemon(holder)
            .volatiles()
            .get::<FlashFire>()
            .is_some();
        if boosted {
            let args = vec![
                Arg::Pokemon(battle.pokemon_ref(holder)),
                Arg::Tag(Tag::From, Some(Box::new(Arg::Effect(flash_fire)))),
            ];
            battle.add(LineKind::Immune, args);
        } else {
            battle.start_volatile(holder, Volatile::FlashFire(FlashFire {}), None);
            let args = vec![
                Arg::Pokemon(battle.pokemon_ref(holder)),
                Arg::Effect(flash_fire),
            ];
            battle.add(LineKind::VolatileStart, args);
        }
        Ok(false)
    }),
    ..Hooks::NONE
};

/// What the condition does beyond the boost: it lasts until its holder leaves.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: None,
    end: None,
};
