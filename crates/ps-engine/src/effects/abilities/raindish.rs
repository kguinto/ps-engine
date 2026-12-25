//! Rain Dish: heals its holder by a sixteenth of its maximum HP, at least 1, at the end
//! of each turn of rain, with `[from] ability: Rain Dish`.
//!
//! The healing comes when the weather makes everyone on the field react to it
//! (Showdown's `onWeather`, `conditions/weather.rs`), as Ice Body's does in snow.
//! Showdown also asks whether the holder sees the rain, which only Utility Umbrella
//! would change, and it isn't in Champions.

use crate::arithmetic::hp_share;
use crate::conditions::Weather;
use crate::effects::Hooks;
use crate::{AbilityId, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    weather: Some(|battle, holder, weather| {
        if weather != Weather::RainDance {
            return Ok(());
        }
        let max = u32::from(battle.state.pokemon(holder).stats().hp);
        let effect = Effect::Ability(AbilityId::new("raindish").expect("an ability"));
        battle.heal(holder, hp_share(max, 1, 16), (effect, holder))?;
        Ok(())
    }),
    ..Hooks::NONE
};
