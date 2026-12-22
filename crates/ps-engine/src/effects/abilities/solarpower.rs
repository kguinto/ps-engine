//! Solar Power: raises its holder's Special Attack by half in the sun, and hurts it by
//! an eighth of its maximum HP at the end of each turn of sun.
//!
//! The hurt comes when the sun makes everyone on the field react to it (Showdown's
//! `onWeather`, `field_countdown.rs`), with `[from] ability: Solar Power` and its holder
//! as the cause.

use crate::effects::{Hooks, ModifyStat};
use crate::modifier::Modifier;
use crate::{AbilityId, ConditionId, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    modify_spa: Some(ModifyStat {
        priority: 5,
        run: |battle, _, _| super::sunny(battle).then_some(Modifier::ONE_AND_A_HALF),
    }),
    weather: Some(|battle, holder, weather| {
        if weather != ConditionId::new("sunnyday").expect("a condition") {
            return Ok(());
        }
        let max = battle.state.pokemon(holder).stats().hp;
        let effect = Effect::Ability(AbilityId::new("solarpower").expect("an ability"));
        battle.damage_by(holder, (max / 8).max(1), effect, holder);
        Ok(())
    }),
    ..Hooks::NONE
};
