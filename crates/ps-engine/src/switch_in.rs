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
//! `t<turn>:switch-in:effect-order`. The engine asks for it only if two tied Pokémon
//! both have an effect at the same priority, since otherwise the order can't matter.
//!
//! An effect is skipped if its holder has fainted or no longer has it by the time its
//! turn comes, as when White Herb has already been used up, or Toxic Spikes have been
//! cleared away by a Poison type that came in first. Pokémon that run out of HP faint
//! after each effect, and the battle may end there.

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
                side.slot_conditions(position.slot).find(id).is_some()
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
/// where they matter.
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

    // Tied Pokémon whose effects share a priority with another tied Pokémon's.
    let mut groups = Vec::new();
    let mut unrolled = Vec::new();
    for tied in tied_groups(&order) {
        let priorities = |position: Position| {
            waiting
                .iter()
                .filter(move |w| w.position == position)
                .map(|w| w.hook.priority)
        };
        let group: Vec<Position> = tied
            .iter()
            .copied()
            .filter(|p| {
                priorities(*p).any(|priority| {
                    tied.iter()
                        .any(|q| q != p && priorities(*q).any(|other| other == priority))
                })
            })
            .collect();
        if group.len() > 1 {
            groups.push(group);
        } else {
            unrolled.push(tied);
        }
    }
    // Showdown sorts everyone on the field, so it meets the ties that can't matter too.
    battle.trace_tie(name, &unrolled, false);
    let mut order: Vec<Position> = order.into_iter().map(|(_, p)| p).collect();
    if groups.is_empty() {
        return Ok(order);
    }
    battle.trace_tie(name, &groups, true);
    let settled = battle.dice.order(name, &groups)?;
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
