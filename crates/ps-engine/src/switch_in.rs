//! What happens once Pokémon have come onto the field together: the entry hazards on
//! their sides, such as Stealth Rock, their abilities and items that act on coming in,
//! and everyone's that act when anyone does. Showdown's `runSwitch`, with the `Update`
//! that follows it when it's an action of its own. A Pokémon dragged in by a move has
//! `runSwitch` run straight away, inside the move's action, so no `Update` follows it
//! there.
//!
//! Showdown gathers every effect that acts, then runs them by priority, then by the
//! recorded speed of their holders, then conditions on the slot before hazards, hazards
//! before abilities and abilities before items (Showdown's sub-orders 3, 4, 7 and 8),
//! then hazards in the order they were set. A condition on the slot, as Healing Wish's,
//! or a hazard acts for the Pokémon coming in, as if it were that Pokémon's. Pokémon with
//! the same recorded speed are put in order once, before any effect runs, by the roll
//! `t<turn>:switch-in:effect-order`. Showdown sorts everyone on the field for it
//! (`getAllActive(true)`, fainted or not), whether or not they have an effect, so once
//! any effect acts, every tied group is rolled here too: the roll lists every order of
//! each, with Showdown's odds, and takes as many numbers from a list as Showdown's
//! shuffle does, though where a Pokémon with no effect goes changes nothing, so the roll
//! says it matters only if two with an effect are tied together. When no effect acts,
//! no order can change anything, so the ties are only traced.
//!
//! An effect is skipped if its holder has fainted or no longer has it by the time its
//! turn comes, as when White Herb has already been used up, or Toxic Spikes have been
//! cleared away by a Poison type that came in first. A condition on the slot is also
//! skipped, though gathered and sorted, if a swap has left its state naming a Pokémon,
//! as Showdown's `fieldEvent` skips it then (`moves/healingwish.rs`). Pokémon that run
//! out of HP faint after each effect, and the battle may end there.

use crate::battle::Battle;
use crate::conditions::{ConditionKind, StartOrder};
use crate::effects::{self, Hook};
use crate::trace::{Bearer, OrderEntry, tied_groups};
use crate::{Effect, Handler, Moment, PokemonId, Position, Question, RollId, StepError};

/// An effect waiting to act.
struct Waiting {
    hook: Hook,
    /// Why it acts: its holder came in, anyone did, or it's a hazard on the side of a
    /// Pokémon coming in.
    handler: Handler,
    holder: PokemonId,
    position: Position,
    effect: Effect,
    /// Where the effect is, if it's a hazard on its holder's side.
    hazard: Option<Hazard>,
    /// Showdown's id for the effect, if it's a condition on its holder's slot.
    slot: Option<&'static str>,
}

/// An entry hazard on the side of a Pokémon coming in, by Showdown's id for it and when
/// it was set.
#[derive(Clone, Copy)]
struct Hazard {
    id: &'static str,
    order: StartOrder,
}

impl Waiting {
    /// Showdown's sub-order: 3 for a condition on a slot and 4 for one on a side, before
    /// abilities and items.
    fn sub_order(&self) -> u8 {
        if self.slot.is_some() {
            3
        } else if self.hazard.is_some() {
            4
        } else {
            effects::sub_order(self.effect)
        }
    }

    /// Whether it's still there to act.
    fn still_there(&self, battle: &Battle<'_>) -> bool {
        let holder = battle.state.pokemon(self.holder);
        if let Some(id) = self.slot {
            return battle.state.position(self.holder).is_some_and(|position| {
                let side = battle.state.side(position.side);
                side.slot_conditions(position.slot)
                    .find(id)
                    .is_some_and(|state| state.condition().acts_on_switch_in())
            });
        }
        if let Some(hazard) = self.hazard {
            let side = battle.state.side(self.holder.side).conditions();
            return side
                .find(hazard.id)
                .is_some_and(|state| state.order() == hazard.order);
        }
        match self.effect {
            Effect::Ability(id) => holder.ability() == id,
            Effect::Item(id) => holder.item() == Some(id) && !battle.ignoring_item(self.holder),
            Effect::Move(_) | Effect::Condition(_) => unreachable!("only abilities and items"),
        }
    }
}

/// Runs the effects of Pokémon that have just come in together, as an action of its
/// own, then checks for waiting effects.
pub(crate) fn run(battle: &mut Battle<'_>, entering: &[PokemonId]) -> Result<(), StepError> {
    run_effects(battle, entering)?;
    // Showdown runs `Update` on everyone on the field.
    battle.check_waiting()
}

/// Runs the effects of Pokémon that have just come in together: Showdown's `runSwitch`.
pub(crate) fn run_effects(
    battle: &mut Battle<'_>,
    entering: &[PokemonId],
) -> Result<(), StepError> {
    battle.moment = Moment::SwitchIn;
    battle.awaiting_switch_in = false;
    if let Some(error) = entering
        .iter()
        .find_map(|id| effects::unported(battle, *id))
    {
        return Err(error);
    }
    let name = battle.count_moment(Question::EffectOrder);
    let mut waiting = gather(battle, entering);
    let order = speed_order(battle, &waiting, name)?;
    let place = |position: Position| order.iter().position(|p| *p == position);
    waiting.sort_by_key(|w| {
        (
            -w.hook.priority,
            place(w.position),
            w.sub_order(),
            w.hazard.map(|hazard| hazard.order),
        )
    });
    if waiting.len() > 1 {
        battle.trace_order(name, |battle| {
            waiting
                .iter()
                .map(|w| OrderEntry {
                    position: w.position,
                    what: Some(w.effect),
                    priority: Some(w.hook.priority),
                    fraction: None,
                    speed: Some(battle.state.pokemon(w.holder).recorded_speed()),
                    sub_order: Some(w.sub_order()),
                })
                .collect()
        });
    }
    for w in waiting {
        if battle.state.pokemon(w.holder).hp() > 0 && w.still_there(battle) {
            battle.trace_handler(w.effect, Bearer::Pokemon(w.holder), w.handler);
            (w.hook.run)(battle, w.holder)?;
            battle.resolve_faints(true, false)?;
            if battle.state.ended() {
                break;
            }
        }
    }
    Ok(())
}

/// Every effect that acts now. An effect that acts when anyone comes in doesn't also act
/// when its holder does, as in Showdown.
fn gather(battle: &Battle<'_>, entering: &[PokemonId]) -> Vec<Waiting> {
    let mut waiting = Vec::new();
    for (position, holder) in battle.state.active() {
        if battle.fainted(holder) {
            continue;
        }
        if entering.contains(&holder) {
            let slot = battle
                .state
                .side(holder.side)
                .slot_conditions(position.slot);
            for state in slot.iter() {
                if let Some(run) = state.condition().switch_in() {
                    waiting.push(Waiting {
                        hook: Hook { priority: 0, run },
                        handler: Handler::SwitchIn,
                        holder,
                        position,
                        effect: state.condition().effect(),
                        hazard: None,
                        slot: Some(state.condition().id()),
                    });
                }
            }
            for state in battle.state.side(holder.side).conditions().iter() {
                if let Some(run) = state.condition().switch_in() {
                    waiting.push(Waiting {
                        hook: Hook { priority: 0, run },
                        handler: Handler::SwitchIn,
                        holder,
                        position,
                        effect: state.condition().effect(),
                        hazard: Some(Hazard {
                            id: state.condition().id(),
                            order: state.order(),
                        }),
                        slot: None,
                    });
                }
            }
        }
        let pokemon = battle.state.pokemon(holder);
        let ability = Effect::Ability(pokemon.ability());
        let item = pokemon.item().map(Effect::Item);
        let hooks = [
            // A breakable ability does nothing under a move that ignores it, as when Mold
            // Breaker's Roar drags its holder in.
            Some((ability, effects::ability(pokemon.ability())))
                .filter(|_| !battle.ability_ignored(holder)),
            // An item its holder ignores does nothing, as with Klutz: Showdown runs these
            // with `singleEvent('SwitchIn')`, which leaves it out (`ignored_items.rs`).
            item.map(|item| (item, pokemon.item().and_then(effects::item)))
                .filter(|_| !battle.ignoring_item(holder)),
        ];
        for (effect, hooks) in hooks.into_iter().flatten() {
            let hooks = hooks.expect("everyone on the field has only ported effects");
            let hook = hooks
                .any_switch_in
                .map(|hook| (hook, Handler::AnySwitchIn))
                .or_else(|| {
                    let start = hooks.switch_in.filter(|_| entering.contains(&holder));
                    start.map(|hook| (hook, Handler::Start))
                });
            if let Some((hook, handler)) = hook {
                waiting.push(Waiting {
                    hook,
                    handler,
                    holder,
                    position,
                    effect,
                    hazard: None,
                    slot: None,
                });
            }
        }
    }
    waiting
}

/// Everyone on the field, fastest first by recorded speed, with ties settled by a roll
/// once any effect acts, as Showdown sorts them all.
fn speed_order(
    battle: &mut Battle<'_>,
    waiting: &[Waiting],
    name: RollId,
) -> Result<Vec<Position>, StepError> {
    let active = battle.state.active();
    let speed = |id: PokemonId| battle.state.pokemon(id).recorded_speed();
    let mut order: Vec<(i32, Position)> = active
        .iter()
        .map(|(position, id)| (speed(*id), *position))
        .collect();
    order.sort_by_key(|(speed, position)| (-speed, *position));

    let groups = tied_groups(&order);
    let mut order: Vec<Position> = order.into_iter().map(|(_, p)| p).collect();
    if waiting.is_empty() || groups.is_empty() {
        // With no effect to act, no order can change anything, so the ties Showdown
        // meets are only traced.
        battle.trace_tie(name, &groups, false);
        return Ok(order);
    }
    battle.trace_tie(name, &groups, true);
    let acting: Vec<Position> = waiting.iter().map(|w| w.position).collect();
    let settled = battle.dice.field_order(name, &groups, &acting)?;
    for (group, settled) in groups.iter().zip(settled) {
        let mut places: Vec<usize> = group
            .iter()
            .map(|p| {
                order
                    .iter()
                    .position(|q| q == p)
                    .expect("it's on the field")
            })
            .collect();
        places.sort_unstable();
        for (place, position) in places.into_iter().zip(settled) {
            order[place] = position;
        }
    }
    Ok(order)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::conditions::{HealingWish, SlotCondition};
    use crate::state::BattleState;
    use crate::trace::{Holder, TraceEvent};
    use crate::{ItemId, Odds, RollRecord, RollValue, Rolls, SideId, Slot, sample_battle};

    /// The sample battle, with p1a, p1b, p2a and p2b given the recorded speeds `speeds`,
    /// in that order, p1a holding `item` and each of `holders` holding it too, and the
    /// ids of the Pokémon in those places.
    fn field_at(item: &str, speeds: [i32; 4], holders: &[usize]) -> (BattleState, [PokemonId; 4]) {
        let (mut state, ids) = sample_battle::at_speeds(item, speeds);
        let item = ItemId::new(item).unwrap();
        for &holder in holders {
            state.pokemon_for_test(ids[holder]).set_item(Some(item));
        }
        (state, ids)
    }

    /// The position of `side` and `slot`.
    fn at(side: SideId, slot: Slot) -> Position {
        Position::new(side, slot)
    }

    /// A tie traced: the groups tied, and whether it was rolled.
    type Tie = (Vec<Vec<Position>>, bool);

    /// Runs the effects of everyone on `state` as if all four had just come in, with the
    /// order of everyone on the field set to `chosen`, if given. Gives back the Pokémon
    /// whose effects ran, in order, the rolls taken and the ties traced, each with
    /// whether it was rolled.
    fn all_come_in(
        state: &BattleState,
        entering: [PokemonId; 4],
        chosen: Option<RollValue>,
    ) -> (Vec<PokemonId>, Vec<RollRecord>, Vec<Tie>) {
        let mut naming = Battle::new(state, Rolls::likeliest(), false);
        naming.moment = Moment::SwitchIn;
        let name = naming.count_moment(Question::EffectOrder);
        let chosen: BTreeMap<_, _> = chosen.map(|value| (name, value)).into_iter().collect();
        let rolls = Rolls {
            chosen: &chosen,
            ..Rolls::likeliest()
        };
        let mut battle = Battle::new(state, rolls, true);
        run_effects(&mut battle, &entering).unwrap();
        assert!(battle.dice.records().iter().all(|record| record.chosen));
        let rolled = battle.dice.records().to_vec();
        let mut ran = Vec::new();
        let mut ties = Vec::new();
        for event in std::mem::take(&mut battle.recorder).finish() {
            match event {
                TraceEvent::Handler {
                    holder: Holder::Pokemon(pokemon),
                    ..
                } => ran.push(pokemon.id),
                TraceEvent::Tie {
                    name: tied_at,
                    tied,
                    rolled,
                    ..
                } if tied_at == name => ties.push((tied, rolled)),
                _ => {}
            }
        }
        (ran, rolled, ties)
    }

    #[test]
    fn everyone_on_the_field_is_sorted_though_only_some_have_an_effect() {
        // All four tie on Speed, and only p1a and p2b hold a Misty Seed: Showdown
        // shuffles all four, so the roll lists every order of the four, and the order set
        // by name puts p2b first.
        let (state, ids) = field_at("mistyseed", [100; 4], &[3]);
        let [p1a, _, _, p2b] = ids;
        let order = vec![
            at(SideId::P2, Slot::B),
            at(SideId::P1, Slot::B),
            at(SideId::P2, Slot::A),
            at(SideId::P1, Slot::A),
        ];
        let (ran, rolled, _) = all_come_in(&state, ids, Some(RollValue::Order(order.clone())));
        assert_eq!(ran, vec![p2b, p1a]);
        let [record] = rolled.as_slice() else {
            panic!("one roll, not {rolled:?}");
        };
        assert_eq!(record.value, RollValue::Order(order));
        assert!(record.matters);
        assert_eq!(
            record.default,
            RollValue::Order(vec![
                at(SideId::P1, Slot::A),
                at(SideId::P1, Slot::B),
                at(SideId::P2, Slot::A),
                at(SideId::P2, Slot::B),
            ])
        );
        assert_eq!(record.options.len(), 24);
        let odds = Odds {
            numerator: 1,
            denominator: 24,
        };
        assert!(record.options.iter().all(|option| option.odds == odds));
        // One number for each place but the last, as Showdown's shuffle of four takes.
        assert_eq!(record.numbers.len(), 3);
    }

    #[test]
    fn one_with_an_effect_is_shuffled_with_those_it_ties_with() {
        // p1a, p1b and p2a tie on Speed and only p1a holds a Misty Seed: no two with an
        // effect tie, but Showdown still shuffles the three, so the roll is made, with
        // every order of the three, and a value naming them all is taken.
        let (state, ids) = field_at("mistyseed", [100, 100, 100, 50], &[]);
        let order = vec![
            at(SideId::P2, Slot::A),
            at(SideId::P1, Slot::A),
            at(SideId::P1, Slot::B),
        ];
        let (ran, rolled, ties) = all_come_in(&state, ids, Some(RollValue::Order(order.clone())));
        assert_eq!(ran, vec![ids[0]]);
        let [record] = rolled.as_slice() else {
            panic!("one roll, not {rolled:?}");
        };
        assert_eq!(record.value, RollValue::Order(order));
        assert!(!record.matters);
        assert_eq!(record.options.len(), 6);
        assert_eq!(record.numbers.len(), 2);
        let group = vec![
            at(SideId::P1, Slot::A),
            at(SideId::P1, Slot::B),
            at(SideId::P2, Slot::A),
        ];
        assert_eq!(ties, vec![(vec![group], true)]);
    }

    #[test]
    fn a_tie_with_no_effect_to_act_is_traced_but_not_rolled() {
        // All four tie on Speed and nobody has an effect that acts as it comes in: no
        // order can change anything, so the tie is only traced.
        let (state, ids) = field_at("leftovers", [100; 4], &[]);
        let (ran, rolled, ties) = all_come_in(&state, ids, None);
        assert!(ran.is_empty());
        assert!(rolled.is_empty());
        let everyone = vec![
            at(SideId::P1, Slot::A),
            at(SideId::P1, Slot::B),
            at(SideId::P2, Slot::A),
            at(SideId::P2, Slot::B),
        ];
        assert_eq!(ties, vec![(vec![everyone], false)]);
    }

    #[test]
    fn a_condition_a_swap_left_on_the_slot_is_sorted_but_does_not_act() {
        // All four tie on Speed and the only effect is Healing Wish's condition on p1a's
        // slot, which a swap has stopped acting on Pokémon coming in. Showdown still
        // gathers it, so it still shuffles everyone, taking the same numbers as if it
        // acted, then skips it: the tie is rolled, though nothing runs.
        let (state, ids) = field_at("leftovers", [100; 4], &[]);
        let mut battle = Battle::new(&state, Rolls::likeliest(), false);
        let swapped = SlotCondition::HealingWish(HealingWish { swapped: true });
        battle.start_slot_condition(at(SideId::P1, Slot::A), swapped, None);
        let everyone = vec![
            at(SideId::P1, Slot::A),
            at(SideId::P1, Slot::B),
            at(SideId::P2, Slot::A),
            at(SideId::P2, Slot::B),
        ];
        let order = RollValue::Order(everyone.iter().rev().copied().collect());
        let (ran, rolled, ties) = all_come_in(&battle.state, ids, Some(order.clone()));
        assert!(ran.is_empty());
        let [record] = rolled.as_slice() else {
            panic!("one roll, not {rolled:?}");
        };
        assert_eq!(record.value, order);
        assert!(!record.matters);
        assert_eq!(record.options.len(), 24);
        assert_eq!(record.numbers.len(), 3);
        assert_eq!(ties, vec![(vec![everyone], true)]);
    }
}
