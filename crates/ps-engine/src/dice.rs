//! Where a step's random results come from as it runs, and the record of each one.
//!
//! A roll is looked up by name among the caller's chosen results first. Otherwise it's
//! the likeliest result, or comes from the caller's list of numbers, each turned into a
//! result with Showdown's arithmetic: `random(n)` is the number times `n`, shifted
//! right by 32 bits.
//!
//! So far the rolls are speed ties, chances, such as a move's accuracy, and damage
//! rolls. A chance or a damage roll takes one number. A tie under a list of numbers is
//! broken the way Showdown shuffles, one number for each place but the last. The engine
//! starts from its own order rather than Showdown's, which it doesn't have, so the same
//! numbers needn't give Showdown's order: the parity check gives ties by name instead.

mod repeated_order;

use std::collections::BTreeSet;

use crate::arithmetic::{self, random};
use crate::{
    EffectName, Odds, Position, Rest, RollId, RollOption, RollRecord, RollValue, Rolls, StepError,
};

/// The random results of one step.
pub(crate) struct Dice<'a> {
    rolls: Rolls<'a>,
    consumed: usize,
    records: Vec<RollRecord>,
    came_up: BTreeSet<RollId>,
    unfit: BTreeSet<RollId>,
}

/// What a step's rolls came to.
pub(crate) struct Thrown {
    pub records: Vec<RollRecord>,
    pub consumed: usize,
    pub unused: Vec<RollId>,
}

impl<'a> Dice<'a> {
    pub(crate) const fn new(rolls: Rolls<'a>) -> Self {
        Self {
            rolls,
            consumed: 0,
            records: Vec::new(),
            came_up: BTreeSet::new(),
            unfit: BTreeSet::new(),
        }
    }

    /// Puts each group of tied positions in order. Each group comes in the order the
    /// likeliest result gives it, and has at least two positions. A group that names a
    /// position more than once, one for each of its things in the tie, is ordered as a
    /// sequence of positions (`dice/repeated_order.rs`).
    pub(crate) fn order(
        &mut self,
        id: RollId,
        groups: &[Vec<Position>],
    ) -> Result<Vec<Vec<Position>>, StepError> {
        self.order_of(id, groups, true)
    }

    /// Puts each group of tied positions in order, as [`Dice::order`] does, for a tie
    /// among everyone on the field, of whom only those at `reacting` act. Every order of
    /// each group is listed all the same, as Showdown shuffles them all, but the roll
    /// matters only if some group holds two of those that act: where one that doesn't
    /// goes, or one that acts among those that don't, changes nothing.
    pub(crate) fn field_order(
        &mut self,
        id: RollId,
        groups: &[Vec<Position>],
        reacting: &[Position],
    ) -> Result<Vec<Vec<Position>>, StepError> {
        let matters = groups.iter().any(|group| {
            group
                .iter()
                .filter(|position| reacting.contains(position))
                .count()
                > 1
        });
        self.order_of(id, groups, matters)
    }

    /// [`Dice::order`], with whether its roll could change anything.
    fn order_of(
        &mut self,
        id: RollId,
        groups: &[Vec<Position>],
        matters: bool,
    ) -> Result<Vec<Vec<Position>>, StepError> {
        let chosen = match self.rolls.chosen.get(&id) {
            Some(RollValue::Order(order)) => Some(order),
            Some(_) => {
                self.unfit.insert(id);
                None
            }
            None => None,
        };
        if groups
            .iter()
            .any(|group| repeated_order::has_repeats(group))
        {
            return self.repeated_order(id, groups, chosen, matters);
        }
        let ordered = if let Some(order) = chosen {
            self.came_up.insert(id);
            groups
                .iter()
                .map(|group| {
                    let mut group = group.clone();
                    group.sort_by_key(|p| order.iter().position(|q| q == p).unwrap_or(usize::MAX));
                    group
                })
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
        let options = every_order(groups);
        let total = u32::try_from(options.len()).expect("ties are between a few Pokémon");
        self.records.push(RollRecord {
            id,
            options: options
                .into_iter()
                .map(|value| RollOption {
                    value: RollValue::Order(value),
                    odds: Odds {
                        numerator: 1,
                        denominator: total,
                    },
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

    /// Puts each group of tied effects in order, as Showdown shuffles tied handlers: for
    /// effects, which an order of positions can't tell apart when one Pokémon has more
    /// than one of them. Each group comes in the order the likeliest result gives it.
    pub(crate) fn effect_order(
        &mut self,
        id: RollId,
        groups: &[Vec<(Position, EffectName)>],
    ) -> Result<Vec<Vec<(Position, EffectName)>>, StepError> {
        let chosen = match self.rolls.chosen.get(&id) {
            Some(RollValue::EffectOrder(order)) => Some(order),
            Some(_) => {
                self.unfit.insert(id);
                None
            }
            None => None,
        };
        let ordered = if let Some(order) = chosen {
            self.came_up.insert(id);
            groups
                .iter()
                .map(|group| {
                    let mut group = group.clone();
                    group.sort_by_key(|e| order.iter().position(|o| o == e).unwrap_or(usize::MAX));
                    group
                })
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
        let options = every_order(groups);
        let total = u32::try_from(options.len()).expect("ties are between a few effects");
        self.records.push(RollRecord {
            id,
            options: options
                .into_iter()
                .map(|value| RollOption {
                    value: RollValue::EffectOrder(value),
                    odds: Odds {
                        numerator: 1,
                        denominator: total,
                    },
                })
                .collect(),
            default: RollValue::EffectOrder(groups.concat()),
            value: RollValue::EffectOrder(ordered.concat()),
            chosen: chosen.is_some(),
            matters: true,
            numbers: groups
                .iter()
                .zip(&ordered)
                .flat_map(|(start, end)| numbers_for(start, end))
                .collect(),
        });
        Ok(ordered)
    }

    /// Whether something with a chance of `numerator` in `denominator` happens, as
    /// Showdown's `randomChance`: it does if `random(denominator)` is below `numerator`.
    /// Showdown makes the roll even when the result is certain, so this takes a number
    /// from the list then too.
    pub(crate) fn chance(
        &mut self,
        id: RollId,
        numerator: u32,
        denominator: u32,
    ) -> Result<bool, StepError> {
        // A chance above certain, as an accuracy raised past 100, is certain: Showdown
        // still draws a number for it.
        let numerator = numerator.min(denominator);
        let chosen = match self.rolls.chosen.get(&id) {
            Some(RollValue::Happens(happens)) => Some(*happens),
            Some(_) => {
                self.unfit.insert(id);
                None
            }
            None => None,
        };
        let likeliest = numerator * 2 >= denominator;
        let (happens, number) = if let Some(happens) = chosen {
            self.came_up.insert(id);
            (happens, None)
        } else {
            match self.rolls.rest {
                Rest::Likeliest => (likeliest, None),
                Rest::List(_) => {
                    let number = self.number()?;
                    (
                        arithmetic::chance(number, numerator, denominator),
                        Some(number),
                    )
                }
            }
        };
        // The smallest number that gives the result.
        let smallest = if happens {
            0
        } else {
            u32::try_from((u64::from(numerator) << 32).div_ceil(u64::from(denominator)))
                .unwrap_or(u32::MAX)
        };
        let odds = |n| Odds {
            numerator: n,
            denominator,
        };
        self.records.push(RollRecord {
            id,
            options: vec![
                RollOption {
                    value: RollValue::Happens(true),
                    odds: odds(numerator),
                },
                RollOption {
                    value: RollValue::Happens(false),
                    odds: odds(denominator - numerator),
                },
            ],
            default: RollValue::Happens(likeliest),
            value: RollValue::Happens(happens),
            chosen: chosen.is_some(),
            matters: numerator > 0 && numerator < denominator,
            numbers: vec![number.unwrap_or(smallest)],
        });
        Ok(happens)
    }

    /// A damage roll, as a percentage from 85 to 100. Showdown's `randomizer` takes
    /// `random(16)` from 100. Each is as likely; with nothing chosen it's 93.
    pub(crate) fn damage(&mut self, id: RollId) -> Result<u8, StepError> {
        const LIKELIEST: u8 = 93;
        let chosen = match self.rolls.chosen.get(&id) {
            Some(RollValue::Damage(percent)) if (85..=100).contains(percent) => Some(*percent),
            Some(_) => {
                self.unfit.insert(id);
                None
            }
            None => None,
        };
        let (percent, number) = if let Some(percent) = chosen {
            self.came_up.insert(id);
            (percent, None)
        } else {
            match self.rolls.rest {
                Rest::Likeliest => (LIKELIEST, None),
                Rest::List(_) => {
                    let number = self.number()?;
                    let below = u8::try_from(random(number, 16)).expect("it's below 16");
                    (100 - below, Some(number))
                }
            }
        };
        // The smallest number that gives the result.
        let smallest = u32::from(100 - percent) << 28;
        self.records.push(RollRecord {
            id,
            options: (85..=100)
                .rev()
                .map(|percent| RollOption {
                    value: RollValue::Damage(percent),
                    odds: Odds {
                        numerator: 1,
                        denominator: 16,
                    },
                })
                .collect(),
            default: RollValue::Damage(LIKELIEST),
            value: RollValue::Damage(percent),
            chosen: chosen.is_some(),
            matters: true,
            numbers: vec![number.unwrap_or(smallest)],
        });
        Ok(percent)
    }

    /// One of a list, as Showdown's `sample`: the item at `random(len)`. A result can
    /// be in the list more than once, which makes it likelier. With nothing chosen it's
    /// the likeliest, the first listed if equal. A chosen result that isn't in the list
    /// doesn't fit.
    pub(crate) fn sample(
        &mut self,
        id: RollId,
        list: &[RollValue],
    ) -> Result<RollValue, StepError> {
        let len = u32::try_from(list.len()).expect("a list to pick from is short");
        let mut options: Vec<RollOption> = Vec::new();
        for value in list {
            match options.iter_mut().find(|option| option.value == *value) {
                Some(option) => option.odds.numerator += 1,
                None => options.push(RollOption {
                    value: value.clone(),
                    odds: Odds {
                        numerator: 1,
                        denominator: len,
                    },
                }),
            }
        }
        let likeliest = options
            .iter()
            .rev()
            .max_by_key(|option| option.odds.numerator)
            .expect("there's something to pick")
            .value
            .clone();
        let chosen = match self.rolls.chosen.get(&id) {
            Some(value) if list.contains(value) => Some(value.clone()),
            Some(_) => {
                self.unfit.insert(id);
                None
            }
            None => None,
        };
        let (value, number) = if let Some(value) = &chosen {
            self.came_up.insert(id);
            (value.clone(), None)
        } else {
            match self.rolls.rest {
                Rest::Likeliest => (likeliest.clone(), None),
                Rest::List(_) => {
                    let number = self.number()?;
                    (
                        arithmetic::sample(number, list)
                            .expect("the list has something in it")
                            .clone(),
                        Some(number),
                    )
                }
            }
        };
        // The smallest number that gives the first place the result is in.
        let place = list.iter().position(|v| *v == value).expect("it's listed") as u64;
        let smallest = u32::try_from((place << 32).div_ceil(u64::from(len)))
            .expect("it's less than 2^32 because the place is less than the length");
        self.records.push(RollRecord {
            id,
            matters: options.len() > 1,
            options,
            default: likeliest,
            value: value.clone(),
            chosen: chosen.is_some(),
            numbers: vec![number.unwrap_or(smallest)],
        });
        Ok(value)
    }

    /// Showdown's shuffle: for each place but the last, swap in one from it onwards.
    fn shuffle<T: Copy>(&mut self, group: &[T]) -> Result<Vec<T>, StepError> {
        let mut group = group.to_vec();
        let len = group.len();
        for i in 0..len.saturating_sub(1) {
            let left = u32::try_from(len - i).expect("ties are between a few Pokémon");
            let pick = random(self.number()?, left) as usize;
            group.swap(i, i + pick);
        }
        Ok(group)
    }

    fn number(&mut self) -> Result<u32, StepError> {
        let Rest::List(numbers) = self.rolls.rest else {
            unreachable!("only a list has numbers");
        };
        let number = *numbers
            .get(self.consumed)
            .ok_or(StepError::RollsExhausted)?;
        self.consumed += 1;
        Ok(number)
    }

    /// The records of the rolls made so far.
    pub(crate) fn records(&self) -> &[RollRecord] {
        &self.records
    }

    /// Whether results that aren't chosen by name come from a list of numbers.
    pub(crate) const fn draws_numbers(&self) -> bool {
        matches!(self.rolls.rest, Rest::List(_))
    }

    /// The records of every roll, how many numbers were used, and the chosen rolls that
    /// didn't come up or didn't fit.
    pub(crate) fn finish(self) -> Thrown {
        let mut unused: BTreeSet<RollId> = self
            .rolls
            .chosen
            .keys()
            .filter(|id| !self.came_up.contains(id))
            .copied()
            .collect();
        unused.extend(self.unfit);
        Thrown {
            records: self.records,
            consumed: self.consumed,
            unused: unused.into_iter().collect(),
        }
    }
}

/// The numbers that make [`Dice::shuffle`] turn `start` into `end`.
fn numbers_for<T: Copy + PartialEq>(start: &[T], end: &[T]) -> Vec<u32> {
    let mut group = start.to_vec();
    let len = group.len();
    (0..len.saturating_sub(1))
        .map(|i| {
            let at = group[i..]
                .iter()
                .position(|p| *p == end[i])
                .expect("an order has the same positions");
            group.swap(i, i + at);
            let left = (len - i) as u64;
            // The smallest number for which `random(number, left)` is `at`.
            u32::try_from((at as u64 * (1 << 32)).div_ceil(left))
                .expect("it's less than 2^32 because `at` is less than `left`")
        })
        .collect()
}

/// Every order the groups can come in, each group in every order.
fn every_order<T: Copy>(groups: &[Vec<T>]) -> Vec<Vec<T>> {
    groups.iter().fold(vec![Vec::new()], |sofar, group| {
        let orders = permutations(group);
        sofar
            .iter()
            .flat_map(|before| {
                orders.iter().map(move |order| {
                    let mut all = before.clone();
                    all.extend(order);
                    all
                })
            })
            .collect()
    })
}

fn permutations<T: Copy>(items: &[T]) -> Vec<Vec<T>> {
    if items.len() <= 1 {
        return vec![items.to_vec()];
    }
    (0..items.len())
        .flat_map(|i| {
            let mut rest = items.to_vec();
            let first = rest.remove(i);
            permutations(&rest).into_iter().map(move |mut order| {
                order.insert(0, first);
                order
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::{Moment, Question};

    fn id() -> RollId {
        RollId {
            turn: 0,
            moment: Moment::SwitchIn,
            occurrence: 1,
            question: Question::EffectOrder,
        }
    }

    const TIED: [Position; 3] = [Position::P1A, Position::P1B, Position::P2A];

    #[test]
    fn a_chosen_order_puts_those_left_out_last() {
        let chosen = BTreeMap::from([(id(), RollValue::Order(vec![Position::P2A]))]);
        let mut dice = Dice::new(Rolls {
            chosen: &chosen,
            rest: Rest::Likeliest,
        });
        let order = dice.order(id(), &[TIED.to_vec()]).unwrap();
        assert_eq!(order, [[Position::P2A, Position::P1A, Position::P1B]]);
        let thrown = dice.finish();
        assert!(thrown.unused.is_empty());
        assert!(thrown.records[0].chosen);
        assert_eq!(thrown.records[0].options.len(), 6);
    }

    #[test]
    fn a_list_shuffles_and_its_numbers_play_it_again() {
        for numbers in [[0, 0], [u32::MAX, u32::MAX], [0x9000_0000, 0x1000_0000]] {
            let mut dice = Dice::new(Rolls::list(&numbers));
            let order = dice.order(id(), &[TIED.to_vec()]).unwrap();
            let thrown = dice.finish();
            assert_eq!(thrown.consumed, 2);
            let again = thrown.records[0].numbers.clone();
            let mut dice = Dice::new(Rolls::list(&again));
            assert_eq!(dice.order(id(), &[TIED.to_vec()]).unwrap(), order);
        }
    }

    /// Whether the roll for a tie among everyone on the field, of whom those at
    /// `reacting` act, matters, with how many results it lists.
    fn field_tie(groups: &[Vec<Position>], reacting: &[Position]) -> (bool, usize) {
        let mut dice = Dice::new(Rolls::likeliest());
        let order = dice.field_order(id(), groups, reacting).unwrap();
        assert_eq!(order, groups);
        let thrown = dice.finish();
        let [record] = thrown.records.as_slice() else {
            panic!("one roll, not {:?}", thrown.records);
        };
        (record.matters, record.options.len())
    }

    #[test]
    fn a_field_tie_with_one_that_acts_lists_every_order_but_cannot_matter() {
        assert_eq!(field_tie(&[TIED.to_vec()], &[Position::P1B]), (false, 6));
    }

    #[test]
    fn a_field_tie_with_two_that_act_together_matters() {
        let reacting = [Position::P1A, Position::P2A];
        assert_eq!(field_tie(&[TIED.to_vec()], &reacting), (true, 6));
        let four = [TIED.to_vec(), vec![Position::P2B]].concat();
        assert_eq!(field_tie(&[four], &reacting), (true, 24));
    }

    #[test]
    fn field_ties_each_with_one_that_acts_cannot_matter() {
        let groups = [
            vec![Position::P1A, Position::P1B],
            vec![Position::P2A, Position::P2B],
        ];
        let reacting = [Position::P1A, Position::P2B];
        assert_eq!(field_tie(&groups, &reacting), (false, 4));
    }

    #[test]
    fn running_out_of_numbers_is_an_error() {
        let mut dice = Dice::new(Rolls::list(&[1]));
        let result = dice.order(id(), &[TIED.to_vec()]);
        assert_eq!(result, Err(StepError::RollsExhausted));
    }
}
