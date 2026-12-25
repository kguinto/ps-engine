//! Thunder: can't miss in rain, and hits only half the time in sun.
//!
//! Showdown changes its accuracy by the target's weather (`onModifyMove`), before
//! anything else changes accuracy. Cloud Nine hides the weather from it
//! (`effective_weather.rs`).

use ps_data::Accuracy;

use super::AttackHooks;
use crate::conditions::Weather;

pub(super) const HOOKS: AttackHooks = AttackHooks {
    accuracy: Some(|battle, _, _| {
        let weather = battle.effective_weather();
        if weather == Some(Weather::RainDance) {
            Some(Accuracy::AlwaysHits)
        } else if weather == Some(Weather::SunnyDay) {
            Some(Accuracy::Percent(50))
        } else {
            None
        }
    }),
    ..AttackHooks::NONE
};
