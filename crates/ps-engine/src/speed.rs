//! A Pokémon's Speed in battle, and the recorded speed that orders actions and effects.
//!
//! Showdown works out Speed from the stat and its stage, then lets effects change it
//! (`getStat`), and orders actions by the result, made negative under Trick Room
//! (Champions' `getActionSpeed`). It keeps the last result as `pokemon.speed`, and
//! records it again at set points: when choices are made, before each action (the
//! engine does both of the first together, as nothing can change Speed between them),
//! and at the end of the turn. Between those points the recorded speed lags
//! behind changes, and the order of effects follows the lagging value.
//!
//! No effect the engine has ported changes Speed, and a battle stops before one that
//! isn't ported can come in, so Speed here is only the stat and its stage. Trick Room
//! isn't ported either.

use crate::battle::Battle;
use crate::{BoostStat, Pokemon, Position, RollId, StepError};

/// A Pokémon's Speed now, as Showdown's `getActionSpeed`.
pub(crate) fn action_speed(pokemon: &Pokemon) -> i32 {
    staged(
        i32::from(pokemon.stats().spe),
        i32::from(pokemon.boosts().get(BoostStat::Spe)),
    )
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
    /// Records the Speed of everyone on the field again, as Showdown's `updateSpeed`.
    pub(crate) fn update_speed(&mut self) {
        for (_, id) in self.state.active() {
            let speed = action_speed(self.state.pokemon(id));
            self.state.pokemon_mut(id).set_recorded_speed(speed);
        }
    }

    /// Puts things in order by a key, lowest first, as Showdown's `speedSort`: those
    /// with the same key are tied, and every tied group is settled by the one roll
    /// `name`. Without a tie, nothing is rolled.
    pub(crate) fn speed_sort<K: Ord + Copy>(
        &mut self,
        mut items: Vec<(K, Position)>,
        name: RollId,
    ) -> Result<Vec<Position>, StepError> {
        items.sort();
        let mut groups: Vec<Vec<Position>> = Vec::new();
        let mut places: Vec<Vec<usize>> = Vec::new();
        for (i, (key, _)) in items.iter().enumerate() {
            if i > 0 && items[i - 1].0 == *key {
                continue;
            }
            let tied: Vec<usize> = (i..items.len())
                .take_while(|&j| items[j].0 == *key)
                .collect();
            if tied.len() > 1 {
                groups.push(tied.iter().map(|&j| items[j].1).collect());
                places.push(tied);
            }
        }
        let mut order: Vec<Position> = items.into_iter().map(|(_, p)| p).collect();
        if groups.is_empty() {
            return Ok(order);
        }
        let settled = self.dice.order(name, &groups)?;
        for (places, settled) in places.into_iter().zip(settled) {
            for (place, position) in places.into_iter().zip(settled) {
                order[place] = position;
            }
        }
        Ok(order)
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
