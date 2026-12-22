//! The end of a turn, once every action has been taken: Showdown's `residual` action and
//! its `Residual` event.
//!
//! Showdown gathers every effect that acts then, and runs them in steps by their
//! `onResidualOrder`, then by the recorded speed of their holders, then by kind. The
//! engine has these: the weather (step 1), Tailwind on each side (step 26), Trick Room
//! then the terrain (step 27), Speed Boost (step 28), White Herb (step 29), and
//! conditions on a Pokémon that last a set number of turns, such as Helping Hand's,
//! which have no step and come last. Weather, Tailwind, Trick Room, terrain and those
//! conditions count down first, and end instead of acting when they run out. Tailwind on
//! both sides is tied, as sides have no Speed, and goes by the step's roll as Pokémon do,
//! each side by its first position.
//!
//! Each step that has effects in it is a moment for rolls, `t3:end-28:effect-order`,
//! counted once when the effects are gathered, whether or not they're tied. The weather
//! then makes every Pokémon on the field react to it, which is the same step's second
//! moment (`end-1#2`), and checks for waiting effects, its third.
//!
//! Pokémon knocked out by an effect faint once it's done (`faint.rs`), and if that wins
//! the battle, the end of the turn stops there, without its `upkeep` line.
//!
//! Conditions on the field, a side or a slot come in with their steps from their own
//! hooks (`conditions.rs`); this counts down those that last a number of turns, through
//! `conditions/lifecycle.rs`, then runs what they do if they're still there. What the
//! weather and terrain do is in `conditions/weather.rs` and `conditions/terrain.rs`.

use crate::battle::Battle;
use crate::conditions::{At, ConditionResidual};
use crate::effects::{self, Residual};
use crate::trace::Holding;
use crate::{
    BattleState, Effect, EffectName, Handler, LineKind, Moment, PokemonId, Position, Question,
    Remaining, Slot, StepError,
};

/// An effect that acts at the end of the turn.
#[derive(Clone, Copy)]
enum Waiting {
    /// A condition on the field, a side or a slot.
    Condition { at: At, residual: ConditionResidual },
    Effect {
        holder: PokemonId,
        position: Position,
        effect: Effect,
        residual: Residual,
    },
    /// A condition on a Pokémon that runs out. None of those the engine has do anything
    /// else at the end of the turn, or say anything when they end.
    Lasting { holder: PokemonId, name: EffectName },
}

impl Waiting {
    /// Its step, or `None` for the last, unnumbered one.
    const fn step(self) -> Option<u8> {
        match self {
            Self::Condition { residual, .. } => residual.order,
            Self::Effect { residual, .. } => Some(residual.order),
            Self::Lasting { .. } => None,
        }
    }
}

/// Runs the end of the turn, up to the `upkeep` line.
pub(crate) fn run(battle: &mut Battle<'_>) -> Result<(), StepError> {
    battle.moment = Moment::End;
    battle.add(LineKind::Spacer, Vec::new());
    battle.update_speed();
    let waiting = gather(battle);

    // Each step is counted once, as the effects are gathered.
    let mut steps: Vec<Option<u8>> = waiting.iter().map(|w| w.step()).collect();
    steps.sort_unstable();
    steps.dedup();
    let mut names = Vec::new();
    for step in steps {
        battle.moment = moment(step);
        names.push((step, battle.count_moment(Question::EffectOrder)));
    }

    for (step, name) in names {
        battle.moment = moment(step);
        let here: Vec<Waiting> = waiting
            .iter()
            .copied()
            .filter(|w| w.step() == step)
            .collect();
        for w in order(battle, here, name)? {
            act(battle, w)?;
            // Showdown tells of knockouts after each effect, and stops if the battle is won.
            battle.resolve_faints(true, false);
            if battle.state.ended() {
                return Ok(());
            }
        }
    }

    battle.moment = Moment::End;
    battle.add(LineKind::Upkeep, Vec::new());
    // Showdown checks for waiting effects after the end of the turn.
    battle.check_waiting()
}

const fn moment(step: Option<u8>) -> Moment {
    match step {
        Some(step) => Moment::EndStep(step),
        None => Moment::End,
    }
}

fn gather(battle: &Battle<'_>) -> Vec<Waiting> {
    let mut waiting: Vec<Waiting> = battle
        .residual_conditions()
        .into_iter()
        .map(|(at, residual)| Waiting::Condition { at, residual })
        .collect();
    for (position, holder) in battle.state.active() {
        if battle.state.pokemon(holder).hp() == 0 {
            continue;
        }
        for (effect, hooks) in effects::of(battle, holder) {
            if let Some(residual) = hooks.residual {
                waiting.push(Waiting::Effect {
                    holder,
                    position,
                    effect,
                    residual,
                });
            }
        }
        for (name, turns) in battle.state.pokemon(holder).volatiles() {
            if turns.is_some() {
                waiting.push(Waiting::Lasting {
                    holder,
                    name: *name,
                });
            }
        }
    }
    waiting
}

/// One step's effects in order. Effects of Pokémon and conditions on slots go by the
/// recorded speed of the Pokémon there, then by kind, and conditions on a side as if it
/// had a Speed of 0, with ties settled by the step's roll. The field's conditions are
/// alone in their steps, or in order of their sub-orders (Trick Room's 1, then the
/// terrain's 7), and the conditions on a Pokémon that run out do nothing else, so their
/// order doesn't matter.
fn order(
    battle: &mut Battle<'_>,
    here: Vec<Waiting>,
    name: crate::RollId,
) -> Result<Vec<Waiting>, StepError> {
    let (mut keyed, mut fixed): (Vec<Waiting>, Vec<Waiting>) = here
        .into_iter()
        .partition(|w| key(&battle.state, w).is_some());
    fixed.sort_by_key(|w| match w {
        Waiting::Condition { residual, .. } => residual.sub_order,
        _ => u8::MAX,
    });
    if keyed.len() < 2 {
        return Ok(fixed.into_iter().chain(keyed).collect());
    }
    // A holder with two effects here is in the order twice: its lower kind first.
    keyed.sort_by_key(|w| key(&battle.state, w).map(|(k, _)| k.1));
    let keys = keyed.iter().filter_map(|w| key(&battle.state, w)).collect();
    let positions = battle.speed_sort(keys, name)?;
    let mut sorted = fixed;
    for position in positions {
        let next = keyed
            .iter()
            .position(|w| key(&battle.state, w).is_some_and(|(_, at)| at == position));
        if let Some(i) = next {
            sorted.push(keyed.remove(i));
        }
    }
    Ok(sorted)
}

/// Where an effect goes in its step's order, and the position it's ordered by, or `None`
/// if it isn't ordered by Speed.
fn key(state: &BattleState, waiting: &Waiting) -> Option<((i32, u8), Position)> {
    match *waiting {
        Waiting::Effect {
            holder,
            position,
            residual,
            ..
        } => {
            let speed = state.pokemon(holder).recorded_speed();
            Some(((-speed, residual.sub_order), position))
        }
        // A side has no Speed.
        Waiting::Condition {
            at: At::Side(side, _),
            residual,
        } => Some(((0, residual.sub_order), Position::new(side, Slot::A))),
        // Showdown finds a slot's conditions through the Pokémon in it.
        Waiting::Condition {
            at: At::Slot(position, _),
            residual,
        } => {
            let speed = state
                .at(position)
                .map_or(0, |id| state.pokemon(id).recorded_speed());
            Some(((-speed, residual.sub_order), position))
        }
        _ => None,
    }
}

fn act(battle: &mut Battle<'_>, waiting: Waiting) -> Result<(), StepError> {
    match waiting {
        Waiting::Condition { at, residual } => {
            let Some(effect) = battle.condition_effect(at) else {
                return Ok(());
            };
            let handler = match at {
                At::Weather | At::Terrain | At::PseudoWeather(_) => Handler::FieldResidual,
                At::Side(..) => Handler::SideResidual,
                At::Slot(..) => Handler::Residual,
            };
            battle.trace_handler(effect, at.holding(), handler);
            if let Some(error) = residual.unported.and_then(|unported| unported(battle)) {
                return Err(error);
            }
            if battle.count_down(at)
                && let Some(run) = residual.run
            {
                run(battle, at.holding())?;
            }
            Ok(())
        }
        Waiting::Effect {
            holder,
            effect,
            residual,
            ..
        } => {
            if effects::still_has(battle, holder, effect) {
                battle.trace_handler(effect, Holding::Pokemon(holder), Handler::Residual);
                (residual.run)(battle, holder)?;
            }
            Ok(())
        }
        Waiting::Lasting { holder, name } => {
            let volatiles = battle.state.pokemon(holder).volatiles();
            if let Some(&Some(turns)) = volatiles.get(&name) {
                let left = match turns.saturating_sub(1) {
                    0 => Remaining::Ended,
                    left => Remaining::Turns(left),
                };
                battle.set_condition(holder, name, left);
            }
            Ok(())
        }
    }
}
