//! Thunder: can't miss in rain, and hits only half the time in sun.
//!
//! Showdown changes its accuracy by the target's weather (`onModifyMove`), before
//! anything else changes accuracy. The weather is the field's: nothing ported lets a
//! Pokémon ignore it, as Utility Umbrella or Cloud Nine would.

use ps_data::Accuracy;

use super::AttackHooks;
use crate::ConditionId;

pub(super) const HOOKS: AttackHooks = AttackHooks {
    accuracy: Some(|battle, _, _| {
        let weather = battle.state.weather()?.id;
        let is = |id| ConditionId::new(id) == Some(weather);
        if is("raindance") {
            Some(Accuracy::AlwaysHits)
        } else if is("sunnyday") {
            Some(Accuracy::Percent(50))
        } else {
            None
        }
    }),
    ..AttackHooks::NONE
};
