//! Rattled: raises its holder's Speed by one stage whenever a Dark, Bug or Ghost attack
//! hurts it, and after Intimidate lowers its Attack.
//!
//! The attacker causes the change from a hit, as Showdown's `boost` takes it from the
//! event. After Intimidate, Showdown's `onAfterBoost` (`stat_changes.rs`) raises its
//! Speed only if Intimidate's drop was still there after its holder's effects had their
//! say and the cap: not at -6 Attack. The Intimidate holder causes that one.

use crate::effects::{DamagingHit, Hooks};
use crate::{AbilityId, BoostStat, Effect, TypeName};

pub(super) const HOOKS: Hooks = Hooks {
    damaging_hit: Some(DamagingHit {
        order: None,
        run: |battle, holder, hit, _| {
            let kinds = [TypeName::Dark, TypeName::Bug, TypeName::Ghost];
            super::raise_when_hit(battle, holder, hit, Some(&kinds), &SPEED, "rattled")
        },
    }),
    after_boost: Some(|battle, holder, attempt| {
        let intimidate = Effect::Ability(AbilityId::new("intimidate").expect("an ability"));
        let atk = |&(stat, change): &(BoostStat, i8)| stat == BoostStat::Atk && change != 0;
        if attempt.effect != intimidate || !attempt.changes.iter().any(atk) {
            return Ok(());
        }
        let rattled = Effect::Ability(AbilityId::new("rattled").expect("an ability"));
        battle.boost(holder, &SPEED, attempt.source, rattled, false)?;
        Ok(())
    }),
    ..Hooks::NONE
};

/// What it raises.
const SPEED: [(BoostStat, i8); 1] = [(BoostStat::Spe, 1)];
