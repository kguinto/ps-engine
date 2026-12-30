//! Putting actions and effects in order, as Showdown's `speedSort`: by priority, its
//! fraction and Speed, highest first, then by sub-order, lowest first, with each group
//! that's still tied settled by one named roll, so the caller can choose how it falls.
//!
//! The roll is an order of positions ([`Battle::speed_sort`]), or, for effects where a
//! holder has more than one of them, an order of effects, each named with its holder's
//! position ([`Battle::speed_sort_effects`]), as the harness names Showdown's shuffle
//! (`names.ts`). For an event Showdown runs on everyone on the field, where only some
//! of them act ([`Battle::speed_sort_field`]), every order is still listed, but the roll
//! says it matters only if two that act are tied together. Speed itself is worked out in
//! `speed.rs`.

use std::cmp::Ordering;

use crate::battle::Battle;
use crate::trace::OrderEntry;
use crate::{Effect, Position, RollId, StepError};

impl Battle<'_> {
    /// Puts things in order, as Showdown's `speedSort`: by priority, its fraction and
    /// Speed, highest first, then by sub-order, lowest first, then by position. Those
    /// with the same precedence are tied, and every tied group is settled by the one roll
    /// `name`, as an order of positions. Without a tie, nothing is rolled. The trace gets
    /// the tie, before its roll, and the order that came of it.
    pub(crate) fn speed_sort(
        &mut self,
        items: Vec<Ranked>,
        name: RollId,
    ) -> Result<Vec<Position>, StepError> {
        let (items, order) = self.sort_ranked(items, name, Settle::Positions(None))?;
        Ok(order.into_iter().map(|i| items[i].position).collect())
    }

    /// Puts everyone on the field in order as [`Battle::speed_sort`] does, for an event
    /// Showdown runs on each of them (`eachEvent`), of whom only those at `reacting` act.
    /// The roll lists every order of each tied group, as Showdown shuffles them all, but
    /// says it matters only if a group holds two that act ([`Dice::field_order`]).
    ///
    /// [`Dice::field_order`]: crate::dice::Dice::field_order
    pub(crate) fn speed_sort_field(
        &mut self,
        items: Vec<Ranked>,
        reacting: &[Position],
        name: RollId,
    ) -> Result<Vec<Position>, StepError> {
        let (items, order) = self.sort_ranked(items, name, Settle::Positions(Some(reacting)))?;
        Ok(order.into_iter().map(|i| items[i].position).collect())
    }

    /// Puts effects in order as [`Battle::speed_sort`] does, giving back where each was in
    /// `items`. Where a holder has more than one of them, an order of positions can't tell
    /// its effects apart, so the roll is an order of effects, each named with its holder's
    /// position, as the harness names Showdown's shuffle then (`names.ts`). Each needs its
    /// effect ([`Ranked::of`]). The same goes where a holder of one of them also holds one
    /// of the effects sorted in the same list that take no part in the order, held at
    /// `others`, as the conditions that only run out at the end of the turn: Showdown
    /// sorts them all together.
    pub(crate) fn speed_sort_effects(
        &mut self,
        items: Vec<Ranked>,
        others: &[Position],
        name: RollId,
    ) -> Result<Vec<usize>, StepError> {
        let shared = items.iter().enumerate().any(|(i, item)| {
            items[..i]
                .iter()
                .any(|other| other.position == item.position)
                || others.contains(&item.position)
        });
        let mut indexed: Vec<(usize, Ranked)> = items.into_iter().enumerate().collect();
        // Stable, so that something in the list twice keeps the order it came in.
        indexed.sort_by_key(|(_, item)| (item.precedence, item.position));
        let (from, items): (Vec<usize>, Vec<Ranked>) = indexed.into_iter().unzip();
        let settle = if shared {
            Settle::Effects
        } else {
            Settle::Positions(None)
        };
        let (_, order) = self.sort_ranked(items, name, settle)?;
        Ok(order.into_iter().map(|i| from[i]).collect())
    }

    /// The core of the sorts: the items, sorted, and the order to take them in, with
    /// each tied group settled as `settle` says.
    fn sort_ranked(
        &mut self,
        mut items: Vec<Ranked>,
        name: RollId,
        settle: Settle<'_>,
    ) -> Result<(Vec<Ranked>, Vec<usize>), StepError> {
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
            let settled: Vec<Vec<usize>> = if let Settle::Positions(reacting) = settle {
                let settled = match reacting {
                    Some(reacting) => self.dice.field_order(name, &groups, reacting)?,
                    None => self.dice.order(name, &groups)?,
                };
                places
                    .iter()
                    .zip(settled)
                    .map(|(tied, settled)| {
                        let mut left = tied.clone();
                        settled
                            .into_iter()
                            .map(|position| {
                                let next = left
                                    .iter()
                                    .position(|&i| items[i].position == position)
                                    .expect("a tie is settled in an order of the same positions");
                                left.remove(next)
                            })
                            .collect()
                    })
                    .collect()
            } else {
                let named = |i: usize| {
                    let what = items[i].what.expect("an effect sorted by effect is named");
                    (items[i].position, what.name())
                };
                let groups: Vec<Vec<_>> = places
                    .iter()
                    .map(|tied| tied.iter().map(|&i| named(i)).collect())
                    .collect();
                let settled = self.dice.effect_order(name, &groups)?;
                places
                    .iter()
                    .zip(settled)
                    .map(|(tied, settled)| {
                        settled
                            .into_iter()
                            .map(|entry| {
                                *tied
                                    .iter()
                                    .find(|&&i| named(i) == entry)
                                    .expect("a tie is settled in an order of the same effects")
                            })
                            .collect()
                    })
                    .collect()
            };
            for (tied, settled) in places.into_iter().zip(settled) {
                for (place, i) in tied.into_iter().zip(settled) {
                    order[place] = i;
                }
            }
        }
        if items.len() > 1 {
            self.trace_order(name, |_| order.iter().map(|&i| items[i].entry()).collect());
        }
        Ok((items, order))
    }
}

/// How a sort settles each tied group.
#[derive(Clone, Copy)]
enum Settle<'a> {
    /// By an order of positions, with the positions of those that act, if only some do,
    /// to tell whether the roll matters.
    Positions(Option<&'a [Position]>),
    /// By an order of effects, each named with its holder's position.
    Effects,
}

/// Where something goes in an order, as Showdown compares actions and handlers
/// (`comparePriority`): by an action's order, lowest first, then by priority, then its
/// fraction, then Speed, highest first, then by sub-order, lowest first. A sort leaves
/// out the parts it doesn't use.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Precedence {
    /// Showdown's `order` for an action: 200 for a move, and 201 for one Quash sent to
    /// the back (`quashed.rs`).
    pub order: Option<u8>,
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
            order: None,
            priority: None,
            fraction: None,
            speed: Some(speed),
            sub_order: None,
        }
    }

    /// With an action's order as well.
    pub(crate) const fn order(self, order: u8) -> Self {
        Self {
            order: Some(order),
            ..self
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
        self.order.cmp(&other.order).then_with(|| {
            (other.priority, other.fraction, other.speed, self.sub_order).cmp(&(
                self.priority,
                self.fraction,
                self.speed,
                other.sub_order,
            ))
        })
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
    use super::*;
    use crate::{Moment, MoveId, Question, RollValue, Rolls, SideId, Slot, sample_battle};

    /// A side's condition at the end of the turn, with no Speed of its own.
    fn condition(side: SideId, id: &str, sub_order: u8) -> Ranked {
        let precedence = Precedence::speed(0).sub_order(sub_order);
        Ranked::new(precedence, Position::new(side, Slot::A))
            .of(Effect::Move(MoveId::new(id).unwrap()))
    }

    #[test]
    fn a_holder_with_two_effects_ties_by_effect() {
        let state = sample_battle::holding("leftovers");
        let mut battle = Battle::new(&state, Rolls::likeliest(), false);
        let name = battle.count_at(Moment::EndStep(26), Question::EffectOrder);
        let items = vec![
            condition(SideId::P2, "reflect", 1),
            condition(SideId::P2, "auroraveil", 10),
            condition(SideId::P1, "reflect", 1),
        ];
        let order = battle.speed_sort_effects(items, &[], name).unwrap();
        // Both sides' Reflect tie, by the likeliest order p1's first, and Aurora Veil
        // comes after them.
        assert_eq!(order, vec![2, 0, 1]);
        let [record] = battle.dice.records() else {
            panic!("one roll");
        };
        let RollValue::EffectOrder(tied) = &record.default else {
            panic!("an order of effects, not {:?}", record.default);
        };
        assert_eq!(tied.len(), 2);
    }

    #[test]
    fn holders_with_one_effect_each_tie_by_position() {
        let state = sample_battle::holding("leftovers");
        let mut battle = Battle::new(&state, Rolls::likeliest(), false);
        let name = battle.count_at(Moment::EndStep(26), Question::EffectOrder);
        let items = vec![
            condition(SideId::P2, "reflect", 1),
            condition(SideId::P1, "reflect", 1),
        ];
        assert_eq!(
            battle.speed_sort_effects(items, &[], name).unwrap(),
            vec![1, 0]
        );
        let [record] = battle.dice.records() else {
            panic!("one roll");
        };
        assert!(matches!(record.default, RollValue::Order(_)));
    }

    #[test]
    fn a_holder_of_an_effect_outside_the_order_ties_by_effect() {
        let state = sample_battle::holding("leftovers");
        let mut battle = Battle::new(&state, Rolls::likeliest(), false);
        let name = battle.count_at(Moment::EndStep(26), Question::EffectOrder);
        let items = vec![
            condition(SideId::P2, "wideguard", 4),
            condition(SideId::P1, "wideguard", 4),
        ];
        // p1a also holds a condition that only runs out, sorted in the same list.
        let others = [Position::new(SideId::P1, Slot::A)];
        assert_eq!(
            battle.speed_sort_effects(items, &others, name).unwrap(),
            vec![1, 0]
        );
        let [record] = battle.dice.records() else {
            panic!("one roll");
        };
        assert!(matches!(record.default, RollValue::EffectOrder(_)));
    }
}
