//! Thick Fat: halves the attacking stat of a Fire or Ice move used on its holder.
//!
//! It changes the attacker's stat, as Showdown's `onSourceModifyAtk` and
//! `onSourceModifySpA`, whose priorities are 6 and 5. Mold Breaker would ignore it, but
//! isn't ported.

use crate::PokemonId;
use crate::TypeName;
use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::damage::Hit;
use crate::effects::{Hooks, ModifierResult, ModifyStat};

pub(super) const HOOKS: Hooks = Hooks {
    source_modify_atk: Some(ModifyStat {
        priority: 6,
        run: weaken,
    }),
    source_modify_spa: Some(ModifyStat {
        priority: 5,
        run: weaken,
    }),
    ..Hooks::NONE
};

#[expect(
    clippy::unnecessary_wraps,
    reason = "every handler in a calculation can stop the battle"
)]
fn weaken(_: &Battle<'_>, _: PokemonId, hit: &Hit<'_>) -> ModifierResult {
    Ok(matches!(hit.kind(), Some(TypeName::Fire | TypeName::Ice)).then_some(Modifier::HALF))
}
