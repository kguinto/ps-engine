//! Avalanche: twice as strong against a target that hurt its user with an attack this
//! turn, as its `basePowerCallback` works out from Showdown's `attackedBy`
//! (`attacked_by.rs`).

use super::AttackHooks;

pub(super) const HOOKS: AttackHooks = AttackHooks {
    power: Some(|battle, hit| {
        let base = hit.usable.data.base_power;
        let hurt = battle
            .state
            .pokemon(hit.user)
            .attacked_by()
            .iter()
            .any(|by| by.source == hit.target && by.damage > 0 && by.this_turn);
        Ok(if hurt { base * 2 } else { base })
    }),
    ..AttackHooks::NONE
};
