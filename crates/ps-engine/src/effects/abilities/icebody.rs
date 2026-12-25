//! Ice Body: heals its holder by a sixteenth of its maximum HP, at least 1, at the end
//! of each turn of snow, with `[from] ability: Ice Body`.
//!
//! The healing comes when the weather makes everyone on the field react to it
//! (Showdown's `onWeather`, `conditions/weather.rs`). Showdown calls it in every weather,
//! and it does nothing but in snow. Its other code, immunity to hail, can't matter:
//! Champions has no hail.

use crate::arithmetic::hp_share;
use crate::conditions::Weather;
use crate::effects::Hooks;
use crate::{AbilityId, Effect};

pub(super) const HOOKS: Hooks = Hooks {
    weather: Some(|battle, holder, weather| {
        if weather != Weather::Snowscape {
            return Ok(());
        }
        let max = u32::from(battle.state.pokemon(holder).stats().hp);
        let effect = Effect::Ability(AbilityId::new("icebody").expect("an ability"));
        battle.heal(holder, hp_share(max, 1, 16), (effect, holder))?;
        Ok(())
    }),
    ..Hooks::NONE
};
