//! Acrobatics: twice as strong when its user holds no item, as its `basePowerCallback`
//! works out.

use super::AttackHooks;

pub(super) const HOOKS: AttackHooks = AttackHooks {
    power: Some(|battle, hit| {
        let base = hit.usable.data.base_power;
        let holds = battle.state.pokemon(hit.user).item().is_some();
        Ok(if holds { base } else { base * 2 })
    }),
    ..AttackHooks::NONE
};
