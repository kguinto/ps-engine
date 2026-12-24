//! Solar Power: raises its holder's Special Attack by half in the sun, and hurts it by
//! an eighth of its maximum HP at the end of each turn of sun.
//!
//! The hurt comes when the sun makes everyone on the field react to it (Showdown's
//! `onWeather`, `conditions/weather.rs`), with `[from] ability: Solar Power` and its holder
//! as the cause.

use crate::arithmetic::Modifier;
use crate::arithmetic::hp_share;
use crate::conditions::Weather;
use crate::effects::{Hooks, ModifyStat};
use crate::{AbilityId, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    modify_spa: Some(ModifyStat {
        priority: 5,
        run: |battle, _, _| Ok(super::sunny(battle).then_some(Modifier::ONE_AND_A_HALF)),
    }),
    weather: Some(|battle, holder, weather| {
        if weather != Weather::SunnyDay {
            return Ok(());
        }
        let max = battle.state.pokemon(holder).stats().hp;
        let effect = Effect::Ability(AbilityId::new("solarpower").expect("an ability"));
        battle.damage_by(holder, hp_share(max, 1, 8), effect, holder)?;
        Ok(())
    }),
    ..Hooks::NONE
};
