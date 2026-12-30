//! An order of positions where a group names a position more than once: one for each of
//! a holder's things in the tie, as when two holders each have two White Herb checks
//! queued before 2026.6.17 (`event_actions.rs`). Only an order of positions comes here
//! ([`Dice::order`], [`Dice::field_order`]), and only for such a group, so every other
//! order roll keeps its own path.
//!
//! The things one position stands for are alike, so an order is a sequence of positions,
//! and a chosen one is read as a sequence: each place takes the next of that position
//! left in the group, and any left over go last, in the order the group came in.
//! Showdown shuffles all k things in a group, so a sequence in which positions appear
//! m₁, m₂, … times comes from m₁!·m₂!·… of its k! orders. Every sequence has the same
//! counts, so each is as likely, but the odds are worked out from them all the same. A
//! list of numbers shuffles the k things as Showdown does, taking k − 1 numbers.

use super::{Dice, numbers_for};
use crate::{Odds, Position, Rest, RollId, RollOption, RollRecord, RollValue, StepError};

impl Dice<'_> {
    /// [`Dice::order`] where some group has a position more than once, with whether its
    /// roll could change anything.
    pub(super) fn repeated_order(
        &mut self,
        id: RollId,
        groups: &[Vec<Position>],
        chosen: Option<&Vec<Position>>,
        matters: bool,
    ) -> Result<Vec<Vec<Position>>, StepError> {
        let ordered: Vec<Vec<Position>> = if let Some(order) = chosen {
            self.came_up.insert(id);
            groups
                .iter()
                .map(|group| in_sequence(group, order))
                .collect()
        } else {
            match self.rolls.rest {
                Rest::Likeliest => groups.to_vec(),
                Rest::List(_) => {
                    let mut ordered = Vec::with_capacity(groups.len());
                    for group in groups {
                        ordered.push(self.shuffle(group)?);
                    }
                    ordered
                }
            }
        };
        let odds = odds(groups);
        self.records.push(RollRecord {
            id,
            options: every_sequence(groups)
                .into_iter()
                .map(|value| RollOption {
                    value: RollValue::Order(value),
                    odds,
                })
                .collect(),
            default: RollValue::Order(groups.concat()),
            value: RollValue::Order(ordered.concat()),
            chosen: chosen.is_some(),
            matters,
            numbers: groups
                .iter()
                .zip(&ordered)
                .flat_map(|(start, end)| numbers_for(start, end))
                .collect(),
        });
        Ok(ordered)
    }
}

/// Whether a group names some position more than once.
pub(super) fn has_repeats(group: &[Position]) -> bool {
    group
        .iter()
        .enumerate()
        .any(|(i, position)| group[..i].contains(position))
}

/// `group` in the sequence `order` gives: each place in it takes the next of that position
/// left in the group, and those left over go last, as they came.
fn in_sequence(group: &[Position], order: &[Position]) -> Vec<Position> {
    let mut left = group.to_vec();
    let mut ordered = Vec::with_capacity(group.len());
    for position in order {
        if let Some(at) = left.iter().position(|p| p == position) {
            ordered.push(left.remove(at));
        }
    }
    ordered.extend(left);
    ordered
}

/// Every sequence the groups can come in, each once, in the order first found.
fn every_sequence(groups: &[Vec<Position>]) -> Vec<Vec<Position>> {
    groups.iter().fold(vec![Vec::new()], |sofar, group| {
        let sequences = sequences(group);
        sofar
            .iter()
            .flat_map(|before| {
                sequences.iter().map(move |sequence| {
                    let mut all = before.clone();
                    all.extend(sequence);
                    all
                })
            })
            .collect()
    })
}

/// Every distinct sequence of the positions in `group`.
fn sequences(group: &[Position]) -> Vec<Vec<Position>> {
    if group.len() <= 1 {
        return vec![group.to_vec()];
    }
    let mut found: Vec<Vec<Position>> = Vec::new();
    for (i, first) in group.iter().enumerate() {
        if group[..i].contains(first) {
            continue;
        }
        let mut rest = group.to_vec();
        rest.remove(i);
        for mut sequence in sequences(&rest) {
            sequence.insert(0, *first);
            found.push(sequence);
        }
    }
    found
}

/// How likely each sequence is: for each group of k, the m₁!·m₂!·… of Showdown's k!
/// shuffles that give it, multiplied across the groups, in lowest terms.
fn odds(groups: &[Vec<Position>]) -> Odds {
    let (mut numerator, mut denominator) = (1u64, 1u64);
    for group in groups {
        denominator *= factorial(group.len());
        let mut counted: Vec<Position> = Vec::new();
        for position in group {
            if !counted.contains(position) {
                counted.push(*position);
                numerator *= factorial(group.iter().filter(|p| *p == position).count());
            }
        }
    }
    let common = gcd(numerator, denominator);
    Odds {
        numerator: u32::try_from(numerator / common).expect("ties are between a few things"),
        denominator: u32::try_from(denominator / common).expect("ties are between a few things"),
    }
}

fn factorial(n: usize) -> u64 {
    (1..=n as u64).product()
}

const fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 { a } else { gcd(b, a % b) }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::{Moment, Question, Rolls};

    fn id() -> RollId {
        RollId {
            turn: 1,
            moment: Moment::After(Position::P1A),
            occurrence: 1,
            question: Question::EventOrder,
        }
    }

    const A: Position = Position::P1A;
    const B: Position = Position::P2A;
    const C: Position = Position::P1B;

    #[test]
    fn unequal_counts_give_each_sequence_its_share() {
        let mut dice = Dice::new(Rolls::likeliest());
        let order = dice.order(id(), &[vec![A, A, B]]).unwrap();
        assert_eq!(order, [[A, A, B]]);
        let record = &dice.finish().records[0];
        let options: Vec<_> = record.options.iter().map(|o| o.value.clone()).collect();
        assert_eq!(
            options,
            [
                RollValue::Order(vec![A, A, B]),
                RollValue::Order(vec![A, B, A]),
                RollValue::Order(vec![B, A, A]),
            ]
        );
        // 2 of Showdown's 6 shuffles give each.
        for option in &record.options {
            assert_eq!(
                option.odds,
                Odds {
                    numerator: 1,
                    denominator: 3
                }
            );
        }
    }

    #[test]
    fn two_each_give_six_sequences() {
        let mut dice = Dice::new(Rolls::likeliest());
        dice.order(id(), &[vec![A, A, B, B]]).unwrap();
        let record = &dice.finish().records[0];
        assert_eq!(record.options.len(), 6);
        assert_eq!(
            record.options[0].odds,
            Odds {
                numerator: 1,
                denominator: 6
            }
        );
    }

    #[test]
    fn three_positions_one_repeated_give_twelve_sequences() {
        let mut dice = Dice::new(Rolls::likeliest());
        dice.order(id(), &[vec![A, A, B, C]]).unwrap();
        let record = &dice.finish().records[0];
        // Showdown shuffles the four things into 4! = 24 orders, all as likely. The two
        // A's can swap without changing the sequence, so each of the 24 / 2! = 12
        // sequences comes from 2 of the 24 orders: 1/12 each.
        assert_eq!(record.options.len(), 12);
        for option in &record.options {
            assert_eq!(
                option.odds,
                Odds {
                    numerator: 1,
                    denominator: 12
                }
            );
        }
    }

    #[test]
    fn a_chosen_sequence_is_followed_place_by_place() {
        let chosen = BTreeMap::from([(id(), RollValue::Order(vec![B, A, B, A]))]);
        let mut dice = Dice::new(Rolls {
            chosen: &chosen,
            rest: Rest::Likeliest,
        });
        let order = dice.order(id(), &[vec![A, A, B, B]]).unwrap();
        assert_eq!(order, [[B, A, B, A]]);
        let thrown = dice.finish();
        assert!(thrown.unused.is_empty());
        assert!(thrown.records[0].chosen);
        assert_eq!(thrown.records[0].value, RollValue::Order(vec![B, A, B, A]));
    }

    #[test]
    fn a_short_chosen_sequence_puts_those_left_last() {
        let chosen = BTreeMap::from([(id(), RollValue::Order(vec![B]))]);
        let mut dice = Dice::new(Rolls {
            chosen: &chosen,
            rest: Rest::Likeliest,
        });
        let order = dice.order(id(), &[vec![A, A, B]]).unwrap();
        assert_eq!(order, [[B, A, A]]);
    }

    #[test]
    fn a_list_shuffles_every_entry_and_its_numbers_play_it_again() {
        for numbers in [
            [0, 0, 0],
            [u32::MAX; 3],
            [0x9000_0000, 0x1000_0000, 0xC000_0000],
        ] {
            let mut dice = Dice::new(Rolls::list(&numbers));
            let order = dice.order(id(), &[vec![A, A, B, B]]).unwrap();
            let thrown = dice.finish();
            // Showdown's shuffle of four takes three numbers.
            assert_eq!(thrown.consumed, 3);
            let again = thrown.records[0].numbers.clone();
            let mut dice = Dice::new(Rolls::list(&again));
            assert_eq!(dice.order(id(), &[vec![A, A, B, B]]).unwrap(), order);
        }
    }
}
