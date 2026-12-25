//! Defiant: raises its holder's Attack by two stages after a foe lowers one of its
//! stats, and Competitive its Special Attack (`competitive.rs`).
//!
//! Showdown's `onAfterEachBoost` runs after each stat that moved (`stat_changes.rs`), so
//! a change that lowers two stats at once raises the stat twice, each right after the
//! drop that set it off. A change with no cause, or caused by its holder or an ally,
//! doesn't set it off. Its holder causes the raise itself, as Showdown's `isSelf`: the
//! ability is shown before it, and a stat already at +6 still gets a line saying it
//! moved by 0.

use crate::effects::Hooks;
use crate::{AbilityId, BoostStat, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    after_each_boost: Some(|battle, holder, attempt, moved| {
        super::stat_drops::raise_after_drop(
            battle,
            holder,
            attempt,
            moved,
            BoostStat::Atk,
            ability(),
        )
    }),
    ..Hooks::NONE
};

fn ability() -> Effect {
    Effect::Ability(AbilityId::new("defiant").expect("an ability"))
}
