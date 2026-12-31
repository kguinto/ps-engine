//! A Pokémon's Speed in battle, and the recorded speed that orders actions and effects.
//!
//! Showdown works out Speed from the stat and its stage, then lets effects change it
//! (`getStat`), and orders actions by the result, made negative under Trick Room
//! (Champions' `getActionSpeed`). It keeps the last result as `pokemon.speed`, and
//! records it again at set points: when choices are made, before each action (the engine
//! does both of the first together, as nothing can change Speed between them), and at the
//! end of the turn. Between those points the recorded speed lags behind changes, and the
//! order of effects follows the lagging value.
//!
//! Effects change Speed through Showdown's `ModifySpe` event, run by the event runner
//! (`event_runner.rs`): the Pokémon's own effects', its side's conditions' and the
//! field's, each from its hook table ([`Hooks::modify_spe`]). Each multiplier is chained
//! in 4096ths, rounding each time, and the result applied once at the end, rounding half
//! down. Paralysis has the lowest priority, so it comes last: it applies the multipliers
//! so far itself, then halves what it gets (`paralysis.rs`). Each handler that runs goes
//! in the trace, every time Speed is worked out. A Pokémon that has fainted with its move
//! still to come is asked too, as the queue is sorted again, and so is one revived where
//! it fainted, waiting to switch back in, but Showdown looks for handlers on a Pokémon
//! and its side only while it's on the field, so only the field's apply to them.
//!
//! Trick Room and the cap of 10,000 aren't handlers in Showdown but checks in
//! `getActionSpeed` and `getStat`, so they stay here. No two ported handlers can tie (a
//! Pokémon's ability and item have different sub-orders, a side's condition another,
//! and paralysis a lower priority), so the event has no roll name
//! ([`Battle::run_untied_event`]), and the harness records Showdown's shuffle there as
//! unnamed (`names.ts`).

use std::ops::ControlFlow;

use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::conditions::PseudoWeather;
use crate::effects::Hooks;
use crate::event_runner;
use crate::{BoostStat, Handler, PokemonId, StepError};

pub(crate) use crate::speed_sort::{Precedence, Ranked};

/// Showdown's highest Speed.
const MOST: u32 = 10_000;

/// How an effect changes the Speed of the Pokémon it's asked about, and its priority:
/// higher goes first. It changes nothing else, so Speed can be worked out at any time.
#[derive(Clone, Copy)]
pub(crate) struct ModifySpe {
    /// Showdown's `onModifySpePriority`.
    pub priority: i8,
    /// Called with the Pokémon whose Speed it is and the Speed so far.
    pub run: fn(&Battle<'_>, PokemonId, &mut SpeedSoFar),
}

/// A Speed as the `ModifySpe` event works it out: the value, and the multipliers chained
/// so far, which Showdown keeps as `this.event.modifier` and applies at the end.
pub(crate) struct SpeedSoFar {
    value: u32,
    modifier: Modifier,
}

impl SpeedSoFar {
    /// Chains another multiplier, as Showdown's `chainModify`.
    pub(crate) const fn chain(&mut self, by: Modifier) {
        self.modifier = self.modifier.chain(by);
    }

    /// Applies the multipliers so far and starts them again, as Showdown's
    /// `finalModify`, giving the result.
    pub(crate) const fn apply_so_far(&mut self) -> u32 {
        self.value = self.modifier.apply(self.value);
        self.modifier = Modifier::ONE;
        self.value
    }

    /// Replaces the value, as a handler that returns a number does.
    pub(crate) const fn set(&mut self, value: u32) {
        self.value = value;
    }
}

/// A Pokémon's Speed now, as Showdown's `getStat('spe')`: its stat at its stage, then the
/// `ModifySpe` event, with each handler that runs in the trace.
///
/// # Errors
///
/// If two handlers tie, which none ported can.
pub(crate) fn speed(battle: &mut Battle<'_>, id: PokemonId) -> Result<u32, StepError> {
    let pokemon = battle.state.pokemon(id);
    let stat = staged(
        i32::from(pokemon.stats().spe),
        i32::from(pokemon.boosts().get(BoostStat::Spe)),
    );
    let hook = |hooks: &Hooks| hooks.modify_spe.map(|hook| (hook.priority, hook.run));
    let mut found = Vec::new();
    // Showdown asks this of a Pokémon that has fainted too, as it sorts its queue, but
    // finds handlers on the Pokémon and its side only while it's on the field
    // (`findEventHandlers` checks `isActive`). So a fainted Pokémon's queued move goes at
    // its stat alone, with no paralysis, and no Tailwind: its stage went as it fainted.
    // The same goes for one revived where it fainted, waiting in its slot to switch back
    // in (`Battle::inactive_in_slot`), as its switch is sorted: its stat and the field's
    // handlers count, but not its side's Tailwind.
    if !battle.fainted(id) && !battle.inactive_in_slot.contains(&id) {
        found = event_runner::on_pokemon(battle, id, Handler::ModifySpe, hook);
        found.extend(event_runner::on_side(
            &battle.state,
            id.side,
            Handler::ModifySpe,
            hook,
        ));
    }
    found.extend(event_runner::on_field(
        &battle.state,
        Handler::ModifySpe,
        hook,
    ));
    // Nothing can take an effect away while the handlers run, and one of a Pokémon
    // that has run out of HP but not yet fainted still runs.
    let found = found
        .into_iter()
        .map(event_runner::Found::even_if_fainted)
        .collect();
    let mut so_far = SpeedSoFar {
        value: u32::try_from(stat).expect("a stat isn't negative"),
        modifier: Modifier::ONE,
    };
    battle.run_untied_event(found, |battle, handler| {
        (handler.hook)(battle, id, &mut so_far);
        Ok(ControlFlow::Continue(()))
    })?;
    Ok(so_far.apply_so_far().min(MOST))
}

/// A Pokémon's Speed for ordering, as Champions' `getActionSpeed`: negative under Trick
/// Room, so that the slowest go first.
///
/// # Errors
///
/// As [`speed`].
pub(crate) fn action_speed(battle: &mut Battle<'_>, id: PokemonId) -> Result<i32, StepError> {
    let speed = i32::try_from(speed(battle, id)?).expect("Speed is at most 10,000");
    Ok(if battle.state.field().has(PseudoWeather::TrickRoom) {
        -speed
    } else {
        speed
    })
}

/// A stat at a stage. Showdown multiplies by 1, 1.5, 2 … 4 for a raised stage and
/// divides for a lowered one, rounding down. In halves, that's (2 + stage) / 2 and
/// 2 / (2 + |stage|).
pub(crate) const fn staged(stat: i32, stage: i32) -> i32 {
    if stage >= 0 {
        stat * (2 + stage) / 2
    } else {
        stat * 2 / (2 - stage)
    }
}

impl Battle<'_> {
    /// Records the Speed of everyone on the field who hasn't fainted again, as Showdown's
    /// `updateSpeed`. That includes a Pokémon revived where it fainted, waiting in its
    /// slot to switch back in (`Battle::inactive_in_slot`), at its stat with the field's
    /// handlers only, as [`speed`] works it out.
    ///
    /// # Errors
    ///
    /// As [`speed`].
    pub(crate) fn update_speed(&mut self) -> Result<(), StepError> {
        for (_, id) in self.state.active() {
            if self.fainted(id) {
                continue;
            }
            let speed = action_speed(self, id)?;
            self.write_recorded_speed(id, speed);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn stages_round_down_as_showdown_does() {
        // Showdown: Math.floor(stat * table[stage]) or Math.floor(stat / table[-stage]).
        let table = [1.0_f64, 1.5, 2.0, 2.5, 3.0, 3.5, 4.0];
        for stat in 1..=600_i32 {
            for stage in -6..=6_i32 {
                let expected = if stage >= 0 {
                    (f64::from(stat) * table[stage.unsigned_abs() as usize]).floor()
                } else {
                    (f64::from(stat) / table[stage.unsigned_abs() as usize]).floor()
                };
                #[allow(clippy::cast_possible_truncation, reason = "small whole numbers")]
                let expected = expected as i32;
                assert_eq!(super::staged(stat, stage), expected, "{stat} at {stage}");
            }
        }
    }
}
