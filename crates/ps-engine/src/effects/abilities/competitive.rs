//! Competitive: raises its holder's Special Attack by two stages after a foe lowers one
//! of its stats, just as Defiant raises Attack (`defiant.rs`).

use crate::effects::Hooks;
use crate::{AbilityId, BoostStat, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    after_each_boost: Some(|battle, holder, attempt, moved| {
        super::stat_drops::raise_after_drop(
            battle,
            holder,
            attempt,
            moved,
            BoostStat::Spa,
            ability(),
        )
    }),
    ..Hooks::NONE
};

fn ability() -> Effect {
    Effect::Ability(AbilityId::new("competitive").expect("an ability"))
}
