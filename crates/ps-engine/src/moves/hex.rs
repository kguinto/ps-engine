//! Hex and Infernal Parade: twice as strong against a target with a status condition,
//! or with Comatose, as their `basePowerCallback` works out.

use super::AttackHooks;

pub(super) const HOOKS: AttackHooks = AttackHooks {
    power: Some(|battle, hit| {
        let base = hit.usable.data.base_power;
        let statused = battle.state.pokemon(hit.target).status().is_some()
            || battle.has_ability(hit.target, "comatose");
        Ok(if statused { base * 2 } else { base })
    }),
    ..AttackHooks::NONE
};
