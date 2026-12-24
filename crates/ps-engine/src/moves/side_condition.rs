//! What the side conditions that moves start share: starting one and saying so, saying
//! it has ended, and how long a screen lasts.
//!
//! Tailwind, Safeguard, Reflect and Light Screen each start a condition on their user's
//! side for a number of turns, failing if it's there already, as Showdown's
//! `addSideCondition` for a condition with no `onSideRestart`, and each says so when it
//! ends. Stealth Rock starts one on the foes' side, for good. A screen lasts 5 turns, or 8 if its user holds Light Clay, as Reflect's and
//! Light Screen's `durationCallback`.

use crate::battle::Battle;
use crate::conditions::{ConditionKind, SideCondition};
use crate::trace::Holding;
use crate::{Arg, Effect, ItemId, LineKind, PokemonId, SideId};

impl Battle<'_> {
    /// Starts a condition on a side from a move, for a number of turns or for good, and
    /// says so, or says it couldn't because the side has it already.
    pub(crate) fn start_side_condition_saying(
        &mut self,
        side: SideId,
        condition: SideCondition,
        turns: Option<u8>,
    ) -> bool {
        if self.state.side(side).conditions().contains(condition.id()) {
            return false;
        }
        let effect = condition.effect();
        self.start_side_condition(side, condition, turns);
        self.add(
            LineKind::SideStart,
            vec![Arg::Side(side), Arg::Effect(effect)],
        );
        true
    }
}

/// Says a condition on a side has ended: its `onSideEnd`.
pub(crate) fn end(battle: &mut Battle<'_>, on: Holding, effect: Effect) {
    if let Holding::Side(side) = on {
        battle.add(
            LineKind::SideEnd,
            vec![Arg::Side(side), Arg::Effect(effect)],
        );
    }
}

/// How many turns a screen started by this user lasts: 5, or 8 if it holds Light Clay.
pub(crate) fn screen_turns(battle: &Battle<'_>, user: PokemonId) -> u8 {
    let clay = ItemId::new("lightclay").expect("an item");
    if battle.state.pokemon(user).item() == Some(clay) {
        8
    } else {
        5
    }
}
