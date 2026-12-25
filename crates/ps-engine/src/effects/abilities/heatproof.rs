//! Heatproof: halves the attacking stat of a Fire move used on its holder, and the
//! damage a burn does to it.
//!
//! The first is Showdown's `onSourceModifyAtk` and `onSourceModifySpA`, at priorities 6
//! and 5 (`damage/stats.rs`). The second is its `onDamage` (`hp_loss.rs`): the burn's
//! damage is halved, rounded down, and stays at least 1. Mold Breaker ignores the
//! first; a burn isn't a move, so nothing ignores the second.

use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::damage::Hit;
use crate::effects::{Damage, Hooks, ModifierResult, ModifyStat};
use crate::hp_loss::DamageCause;
use crate::id::status_condition;
use crate::{Effect, PokemonId, StatusId, TypeName};

pub(super) const HOOKS: Hooks = Hooks {
    source_modify_atk: Some(ModifyStat {
        priority: 6,
        run: weaken,
    }),
    source_modify_spa: Some(ModifyStat {
        priority: 5,
        run: weaken,
    }),
    damage: Some(Damage {
        priority: 0,
        run: |_, _, amount, cause, _| {
            let burn = Effect::Condition(status_condition(StatusId::Brn));
            Ok(Some(if cause == DamageCause::Effect(burn) {
                amount / 2
            } else {
                amount
            }))
        },
    }),
    ..Hooks::NONE
};

#[expect(
    clippy::unnecessary_wraps,
    reason = "every handler in a calculation can stop the battle"
)]
fn weaken(_: &Battle<'_>, _: PokemonId, hit: &Hit<'_>) -> ModifierResult {
    Ok((hit.kind() == Some(TypeName::Fire)).then_some(Modifier::HALF))
}
