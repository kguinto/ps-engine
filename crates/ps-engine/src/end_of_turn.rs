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
//! What the weather, terrain, Trick Room and Tailwind do then is in
//! `field_countdown.rs`.

use crate::battle::Battle;
use crate::effects::{self, Residual};
use crate::field_countdown;
use crate::speed::{Precedence, Ranked};
use crate::trace::{Holding, tied_groups};
use crate::{
    BattleState, Effect, EffectName, Handler, LineKind, Moment, MoveId, PokemonId, Position,
    Question, RollId, SideId, Slot, StepError,
};

/// An effect that acts at the end of the turn.
#[derive(Clone, Copy)]
enum Waiting {
    Weather,
    Tailwind(SideId),
    TrickRoom,
    Terrain,
    Effect {
        holder: PokemonId,
        position: Position,
        effect: Effect,
        residual: Residual,
    },
    /// A condition on a Pokémon that runs out. None of those the engine has do anything
    /// else at the end of the turn, or say anything when they end.
    Lasting {
        holder: PokemonId,
        name: EffectName,
    },
}

impl Waiting {
    /// Its step, or `None` for the last, unnumbered one.
    const fn step(self) -> Option<u8> {
        match self {
            Self::Weather => Some(1),
            Self::Tailwind(_) => Some(26),
            Self::TrickRoom | Self::Terrain => Some(27),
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
    let mut waiting = Vec::new();
    if battle.state.weather().is_some() {
        waiting.push(Waiting::Weather);
    }
    for side in SideId::ALL {
        if battle.state.side(side).has_condition("tailwind") {
            waiting.push(Waiting::Tailwind(side));
        }
    }
    // Trick Room's sub-order is 1 and the terrain's 7, in the same step.
    if battle.state.has_field("trickroom") {
        waiting.push(Waiting::TrickRoom);
    }
    if battle.state.terrain().is_some() {
        waiting.push(Waiting::Terrain);
    }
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

/// One step's effects in order. Effects of Pokémon go by recorded speed, then by kind,
/// and Tailwind on each side as if it had a Speed of 0, with ties settled by the step's
/// roll. The field's effects are alone in their steps, or in a fixed order, and the
/// conditions that run out do nothing else, so their order doesn't matter.
fn order(
    battle: &mut Battle<'_>,
    here: Vec<Waiting>,
    name: RollId,
) -> Result<Vec<Waiting>, StepError> {
    let (mut keyed, fixed): (Vec<Waiting>, Vec<Waiting>) = here
        .into_iter()
        .partition(|w| key(&battle.state, w).is_some());
    trace_lasting_ties(battle, &fixed, name);
    if keyed.len() < 2 {
        return Ok(fixed.into_iter().chain(keyed).collect());
    }
    // A holder with two effects here is in the order twice: its lower kind first.
    keyed.sort_by_key(|w| key(&battle.state, w).map(|ranked| ranked.precedence.sub_order));
    let keys = keyed.iter().filter_map(|w| key(&battle.state, w)).collect();
    let positions = battle.speed_sort(keys, name)?;
    let mut sorted = fixed;
    for position in positions {
        let next = keyed
            .iter()
            .position(|w| key(&battle.state, w).is_some_and(|ranked| ranked.position == position));
        if let Some(i) = next {
            sorted.push(keyed.remove(i));
        }
    }
    Ok(sorted)
}

/// Where an effect goes in its step's order, and the position it's ordered by, or `None`
/// if it isn't ordered by Speed.
fn key(state: &BattleState, waiting: &Waiting) -> Option<Ranked> {
    match *waiting {
        Waiting::Effect {
            holder,
            position,
            effect,
            residual,
        } => {
            let speed = state.pokemon(holder).recorded_speed();
            let precedence = Precedence::speed(speed).sub_order(residual.sub_order);
            Some(Ranked::new(precedence, position).of(effect))
        }
        // A side has no Speed, and 5 is Tailwind's `onSideResidualSubOrder`.
        Waiting::Tailwind(side) => {
            let tailwind = Effect::Move(MoveId::new("tailwind").expect("a move"));
            let precedence = Precedence::speed(0).sub_order(5);
            Some(Ranked::new(precedence, Position::new(side, Slot::A)).of(tailwind))
        }
        _ => None,
    }
}

/// Records the ties between conditions that run out, by their holders' recorded speed.
/// Showdown shuffles them, but they do nothing else, so the engine doesn't roll.
fn trace_lasting_ties(battle: &mut Battle<'_>, fixed: &[Waiting], name: RollId) {
    if !battle.tracing() {
        return;
    }
    let mut lasting: Vec<(i32, Position)> = fixed
        .iter()
        .filter_map(|w| match *w {
            Waiting::Lasting { holder, .. } => Some((
                battle.state.pokemon(holder).recorded_speed(),
                battle.state.position(holder)?,
            )),
            _ => None,
        })
        .collect();
    lasting.sort_by_key(|(speed, position)| (-speed, *position));
    battle.trace_tie(name, &tied_groups(&lasting), false);
}

fn act(battle: &mut Battle<'_>, waiting: Waiting) -> Result<(), StepError> {
    let on_field = |battle: &mut Battle<'_>, effect| {
        battle.trace_handler(effect, Holding::Field, Handler::FieldResidual);
    };
    match waiting {
        Waiting::Weather => {
            if let Some(weather) = battle.state.weather() {
                on_field(battle, Effect::Condition(weather.id));
            }
            field_countdown::weather(battle)
        }
        Waiting::Terrain => {
            if let Some(terrain) = battle.state.terrain() {
                on_field(battle, Effect::Move(terrain.id));
            }
            field_countdown::terrain(battle)
        }
        Waiting::TrickRoom => {
            on_field(
                battle,
                Effect::Move(MoveId::new("trickroom").expect("a move")),
            );
            field_countdown::trick_room(battle);
            Ok(())
        }
        Waiting::Tailwind(side) => {
            let tailwind = Effect::Move(MoveId::new("tailwind").expect("a move"));
            battle.trace_handler(tailwind, Holding::Side(side), Handler::SideResidual);
            field_countdown::tailwind(battle, side);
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
                let left = field_countdown::count_down(turns);
                battle.set_condition(Holding::Pokemon(holder), name, left);
            }
            Ok(())
        }
    }
}
