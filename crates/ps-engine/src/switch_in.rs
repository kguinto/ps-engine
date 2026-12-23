//! What happens once Pokémon have come onto the field together: their abilities and items
//! that act on coming in, and everyone's that act when anyone does. Showdown's
//! `runSwitch`, with the `Update` that follows it when it's an action of its own. A
//! Pokémon dragged in by a move has `runSwitch` run straight away, inside the move's
//! action, so no `Update` follows it there.
//!
//! Showdown gathers every effect that acts, then runs them by priority, then by the
//! recorded speed of their holders, then abilities before items. Pokémon with the same
//! recorded speed are put in order once, before any effect runs, by the roll
//! `t<turn>:switch-in:effect-order`. The engine asks for it only if two tied Pokémon
//! both have an effect at the same priority, since otherwise the order can't matter.
//!
//! An effect is skipped if its holder has fainted or no longer has it by the time its
//! turn comes, as when White Herb has already been used up.

use crate::battle::Battle;
use crate::effects::{self, Hook};
use crate::trace::{Holding, OrderEntry, tied_groups};
use crate::{Effect, Handler, Moment, PokemonId, Position, Question, RollId, StepError};

/// An effect waiting to act.
struct Waiting {
    hook: Hook,
    /// Whether it acts because anyone came in, rather than its holder.
    handler: Handler,
    holder: PokemonId,
    position: Position,
    effect: Effect,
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
            effects::sub_order(w.effect),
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
                    sub_order: Some(effects::sub_order(w.effect)),
                })
                .collect()
        });
    }
    for w in waiting {
        let holder = battle.state.pokemon(w.holder);
        let still = match w.effect {
            Effect::Ability(id) => holder.ability() == id,
            Effect::Item(id) => holder.item() == Some(id),
            Effect::Move(_) | Effect::Condition(_) => unreachable!("only abilities and items"),
        };
        if holder.hp() > 0 && still {
            battle.trace_handler(w.effect, Holding::Pokemon(w.holder), w.handler);
            (w.hook.run)(battle, w.holder)?;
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
        let pokemon = battle.state.pokemon(holder);
        let ability = Effect::Ability(pokemon.ability());
        let item = pokemon.item().map(Effect::Item);
        let hooks = [
            // A breakable ability does nothing under a move that ignores it, as when Mold
            // Breaker's Roar drags its holder in.
            Some((ability, effects::ability(pokemon.ability())))
                .filter(|_| !battle.ability_ignored(holder)),
            item.map(|item| (item, pokemon.item().and_then(effects::item))),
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
