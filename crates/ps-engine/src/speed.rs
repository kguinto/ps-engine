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
//! The effects the engine has that change Speed are Choice Scarf (×1.5), Iron Ball
//! (×0.5), Swift Swim in rain (×2), Chlorophyll in the sun (×2) and Tailwind (×2).
//! Showdown chains their multipliers in 4096ths, rounding each time, then applies the
//! result rounding half down. These multipliers chain exactly, so their order doesn't
//! matter. Paralysis comes after them all: it applies them, then halves what it gets. A
//! battle stops before any other effect that changes Speed can come in or be used.
//! Speed is at most 10,000.

use std::cmp::Ordering;

use crate::battle::Battle;
use crate::conditions::{PseudoWeather, Tailwind, Weather};
use crate::trace::OrderEntry;
use crate::{
    AbilityId, BattleState, BoostStat, Effect, ItemId, PokemonId, Position, RollId, StatusId,
    StepError,
};

/// Showdown's highest Speed.
const MOST: i32 = 10_000;

/// A Pokémon's Speed now, as Showdown's `getStat('spe')`.
pub(crate) fn speed(state: &BattleState, id: PokemonId) -> i32 {
    let pokemon = state.pokemon(id);
    let stat = staged(
        i32::from(pokemon.stats().spe),
        i32::from(pokemon.boosts().get(BoostStat::Spe)),
    );
    let mut modifier = 4096;
    if pokemon.item() == ItemId::new("choicescarf") {
        modifier = chain(modifier, 6144);
    }
    if pokemon.item() == ItemId::new("ironball") {
        modifier = chain(modifier, 2048);
    }
    let rain = state.field().weather_is(Weather::RainDance);
    if rain && pokemon.ability() == AbilityId::new("swiftswim").expect("an ability") {
        modifier = chain(modifier, 8192);
    }
    if state.field().weather_is(Weather::SunnyDay)
        && pokemon.ability() == AbilityId::new("chlorophyll").expect("an ability")
    {
        modifier = chain(modifier, 8192);
    }
    if state.side(id.side).conditions().get::<Tailwind>().is_some() {
        modifier = chain(modifier, 8192);
    }
    // Showdown's `modify`: the value times the multiplier, rounded half down.
    let mut speed = (stat * modifier + 2047) / 4096;
    // Paralysis acts last: it applies the multipliers so far, then halves the result,
    // rounding down. Showdown skips the halving for Quick Feet, which isn't ported.
    if pokemon.status() == Some(StatusId::Par) {
        speed = speed * 50 / 100;
    }
    speed.min(MOST)
}

/// A Pokémon's Speed for ordering, as Champions' `getActionSpeed`: negative under Trick
/// Room, so that the slowest go first.
pub(crate) fn action_speed(state: &BattleState, id: PokemonId) -> i32 {
    let speed = speed(state, id);
    if state.field().has(PseudoWeather::TrickRoom) {
        -speed
    } else {
        speed
    }
}

/// Showdown's `chainModify`: two multipliers in 4096ths, multiplied and rounded.
const fn chain(previous: i32, next: i32) -> i32 {
    (previous * next + 2048) >> 12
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
    pub(crate) fn update_speed(&mut self) {
        for (_, id) in self.state.active() {
            if self.fainted(id) {
                continue;
            }
            let speed = action_speed(&self.state, id);
            self.state.pokemon_mut(id).set_recorded_speed(speed);
        }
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
