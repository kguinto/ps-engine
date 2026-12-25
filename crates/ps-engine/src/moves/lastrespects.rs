//! Last Respects: 50 more power for each time one of its user's side's Pokémon has
//! fainted in the battle (Showdown's `totalFainted`, `state.rs`), as its
//! `basePowerCallback` works out.

use super::AttackHooks;

pub(super) const HOOKS: AttackHooks = AttackHooks {
    power: Some(|battle, hit| {
        let fainted = battle.state.side(hit.user.side).total_fainted();
        Ok(50 + 50 * u32::from(fainted))
    }),
    ..AttackHooks::NONE
};
