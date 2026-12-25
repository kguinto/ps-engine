//! Dry Skin: a Water move aimed at its holder heals it instead, Fire moves hit it harder,
//! and the weather heals it in rain and hurts it in sun.
//!
//! - A Water move aimed at its holder by someone else heals it by a quarter of its
//!   maximum HP instead, or it's immune if it's at full HP, as Volt Absorb does with
//!   Electric moves: Showdown's `onTryHit`, before type immunity (`try_hit.rs`).
//! - A Fire move aimed at it has a quarter more power: its `onSourceBasePower`, at
//!   priority 17 (`damage/base_power.rs`).
//! - At the end of each turn of rain it heals by an eighth of its maximum HP, and in sun
//!   it's hurt by an eighth, as its holder's own doing, when the weather makes everyone
//!   on the field react to it (Showdown's `onWeather`, `conditions/weather.rs`). Showdown
//!   also asks whether the holder sees the weather, which only Utility Umbrella would
//!   change, and it isn't in Champions.
//!
//! Mold Breaker gets past the first two (`broken_abilities.rs`).

use crate::arithmetic::{Modifier, hp_share};
use crate::conditions::Weather;
use crate::effects::{BasePower, Hooks};
use crate::try_hit::TryHit;
use crate::{AbilityId, Effect, TypeName};

pub(super) const HOOKS: Hooks = Hooks {
    try_hit: Some(TryHit {
        priority: 0,
        run: |battle, _, at| {
            super::absorb(
                battle,
                at,
                TypeName::Water,
                ID,
                |battle, holder, user, ability| {
                    let max = u32::from(battle.state.pokemon(holder).stats().hp);
                    Ok(battle.heal(holder, hp_share(max, 1, 4), (ability, user))? > 0)
                },
            )
        },
    }),
    source_base_power: Some(BasePower {
        priority: 17,
        run: |_, _, hit, _| Ok((hit.kind() == Some(TypeName::Fire)).then_some(Modifier::of(5120))),
    }),
    weather: Some(|battle, holder, weather| {
        let max = battle.state.pokemon(holder).stats().hp;
        let effect = Effect::Ability(AbilityId::new(ID).expect("an ability"));
        match weather {
            Weather::RainDance => {
                battle.heal(holder, hp_share(max, 1, 8), (effect, holder))?;
            }
            Weather::SunnyDay => {
                battle.damage_by(holder, hp_share(max, 1, 8), effect, holder)?;
            }
            Weather::Sandstorm | Weather::Snowscape => {}
        }
        Ok(())
    }),
    ..Hooks::NONE
};

const ID: &str = "dryskin";
