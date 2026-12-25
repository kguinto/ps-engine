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
//! still to come is asked too, as the queue is sorted again, but Showdown looks for
//! handlers on a Pokémon and its side only while it's on the field, so only the field's
//! apply to it.
//!
//! Trick Room and the cap of 10,000 aren't handlers in Showdown but checks in
//! `getActionSpeed` and `getStat`, so they stay here. No two ported handlers can tie (a
//! Pokémon's ability and item have different sub-orders, a side's condition another,
//! and paralysis a lower priority), so the event has no roll name
//! ([`Battle::run_untied_event`]), and the harness records Showdown's shuffle there as
//! unnamed (`names.ts`).

use std::cmp::Ordering;
use std::ops::ControlFlow;

use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::conditions::PseudoWeather;
use crate::effects::Hooks;
use crate::event_runner;
use crate::trace::OrderEntry;
use crate::{BoostStat, Effect, Handler, PokemonId, Position, RollId, StepError};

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
    if !battle.fainted(id) {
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
    /// `updateSpeed`.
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

    /// Puts things in order, as Showdown's `speedSort`: by priority, its fraction and
    /// Speed, highest first, then by sub-order, lowest first, then by position. Those
    /// with the same precedence are tied, and every tied group is settled by the one roll
    /// `name`. Without a tie, nothing is rolled. The trace gets the tie, before its roll,
    /// and the order that came of it.
    pub(crate) fn speed_sort(
        &mut self,
        mut items: Vec<Ranked>,
        name: RollId,
    ) -> Result<Vec<Position>, StepError> {
        // Stable, so that something in the list twice keeps the order it came in.
        items.sort_by_key(|item| (item.precedence, item.position));
        let mut places: Vec<Vec<usize>> = Vec::new();
        for i in 0..items.len() {
            if i > 0 && items[i - 1].precedence == items[i].precedence {
                continue;
            }
            let tied: Vec<usize> = (i..items.len())
                .take_while(|&j| items[j].precedence == items[i].precedence)
                .collect();
            if tied.len() > 1 {
                places.push(tied);
            }
        }
        let mut order: Vec<usize> = (0..items.len()).collect();
        if !places.is_empty() {
            let groups: Vec<Vec<Position>> = places
                .iter()
                .map(|tied| tied.iter().map(|&i| items[i].position).collect())
                .collect();
            self.trace_tie(name, &groups, true);
            let settled = self.dice.order(name, &groups)?;
            for (tied, settled) in places.into_iter().zip(settled) {
                let mut left = tied.clone();
                for (place, position) in tied.into_iter().zip(settled) {
                    let next = left
                        .iter()
                        .position(|&i| items[i].position == position)
                        .expect("a tie is settled in an order of the same positions");
                    order[place] = left.remove(next);
                }
            }
        }
        if items.len() > 1 {
            self.trace_order(name, |_| order.iter().map(|&i| items[i].entry()).collect());
        }
        Ok(order.into_iter().map(|i| items[i].position).collect())
    }
}

/// Whether any two things are tied, so that sorting them would roll.
pub(crate) fn has_tie(items: &[Ranked]) -> bool {
    items.iter().enumerate().any(|(i, item)| {
        items[i + 1..]
            .iter()
            .any(|other| other.precedence == item.precedence)
    })
}

/// Where something goes in an order, as Showdown compares actions and handlers
/// (`comparePriority`): by priority, then its fraction, then Speed, highest first, then
/// by sub-order, lowest first. A sort leaves out the parts it doesn't use.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Precedence {
    pub priority: Option<i8>,
    /// In tenths: Stall's −0.1 is −1.
    pub fraction: Option<i8>,
    pub speed: Option<i32>,
    pub sub_order: Option<u8>,
}

impl Precedence {
    /// By Speed alone.
    pub(crate) const fn speed(speed: i32) -> Self {
        Self {
            priority: None,
            fraction: None,
            speed: Some(speed),
            sub_order: None,
        }
    }

    /// With a priority as well.
    pub(crate) const fn priority(self, priority: i8) -> Self {
        Self {
            priority: Some(priority),
            ..self
        }
    }

    /// With a fraction of priority, in tenths, as well.
    pub(crate) const fn fraction(self, fraction: i8) -> Self {
        Self {
            fraction: Some(fraction),
            ..self
        }
    }

    /// With a sub-order as well.
    pub(crate) const fn sub_order(self, sub_order: u8) -> Self {
        Self {
            sub_order: Some(sub_order),
            ..self
        }
    }
}

impl Ord for Precedence {
    fn cmp(&self, other: &Self) -> Ordering {
        // A sort fills in the same parts for everything in it, so `None` never meets
        // `Some`.
        (other.priority, other.fraction, other.speed, self.sub_order).cmp(&(
            self.priority,
            self.fraction,
            self.speed,
            other.sub_order,
        ))
    }
}

impl PartialOrd for Precedence {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Something to put in order: where it goes, whose it is, and which move or effect it
/// is, for the trace.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ranked {
    pub precedence: Precedence,
    pub position: Position,
    pub what: Option<Effect>,
}

impl Ranked {
    pub(crate) const fn new(precedence: Precedence, position: Position) -> Self {
        Self {
            precedence,
            position,
            what: None,
        }
    }

    /// Naming the move or effect it is, for the trace.
    pub(crate) const fn of(self, what: Effect) -> Self {
        Self {
            what: Some(what),
            ..self
        }
    }

    fn entry(&self) -> OrderEntry {
        OrderEntry {
            position: self.position,
            what: self.what,
            priority: self.precedence.priority,
            fraction: self.precedence.fraction,
            speed: self.precedence.speed,
            sub_order: self.precedence.sub_order,
        }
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
