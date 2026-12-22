//! The end of a turn, once every action has been taken: Showdown's `residual` action and
//! its `Residual` event.
//!
//! Showdown gathers every effect that acts then, and runs them in steps by their
//! `onResidualOrder`, then by the recorded speed of their holders, then by kind. The
//! engine has these: the weather (step 1), the terrain (step 27), Speed Boost (step 28),
//! White Herb (step 29), and conditions on a Pokémon that last a set number of turns,
//! such as Helping Hand's, which have no step and come last. Weather, terrain and those
//! conditions count down first, and end instead of acting when they run out.
//!
//! Each step that has effects in it is a moment for rolls, `t3:end-28:effect-order`,
//! counted once when the effects are gathered, whether or not they're tied. The weather
//! then makes every Pokémon on the field react to it, which is the same step's second
//! moment (`end-1#2`), and checks for waiting effects, its third.
//!
//! Only a sandstorm does anything to Pokémon: it takes a sixteenth of the HP of each
//! that isn't a Rock, Ground or Steel type and doesn't have Sand Veil. A Pokémon that
//! faints from it, or that has a Sitrus Berry to eat, stops the battle, as neither is
//! ported. So does Grassy Terrain if anyone could be healed by it.

use std::borrow::Cow;

use crate::battle::Battle;
use crate::effects::{self, Residual};
use crate::{
    AbilityId, Arg, ConditionId, Effect, EffectName, ItemId, LineKind, Moment, MoveId, PokemonId,
    Position, Question, StepError, Tag, TypeName,
};

/// An effect that acts at the end of the turn.
#[derive(Clone, Copy)]
enum Waiting {
    Weather,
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

/// Showdown's order for an effect with no `onResidualOrder`: after every other.
const LAST: u8 = u8::MAX;

impl Waiting {
    /// Its step, or `None` for the last, unnumbered one.
    const fn step(self) -> Option<u8> {
        match self {
            Self::Weather => Some(1),
            Self::Terrain => Some(27),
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
        }
    }

    battle.moment = Moment::End;
    battle.add(LineKind::Upkeep, Vec::new());
    // Showdown checks for waiting effects after the end of the turn. Nothing ported acts.
    battle.count_moment(Question::EffectOrder);
    Ok(())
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
/// with ties settled by the step's roll. The conditions that run out do nothing else,
/// so their order doesn't matter.
fn order(
    battle: &mut Battle<'_>,
    here: Vec<Waiting>,
    name: crate::RollId,
) -> Result<Vec<Waiting>, StepError> {
    let keyed: Vec<_> = here
        .iter()
        .filter_map(|w| match *w {
            Waiting::Effect {
                holder,
                position,
                residual,
                ..
            } => {
                let speed = battle.state.pokemon(holder).recorded_speed();
                Some(((-speed, residual.sub_order), position))
            }
            _ => None,
        })
        .collect();
    if keyed.len() < 2 {
        return Ok(here);
    }
    let positions = battle.speed_sort(keyed, name)?;
    let mut sorted: Vec<Waiting> = here
        .iter()
        .copied()
        .filter(|w| !matches!(w, Waiting::Effect { .. }))
        .collect();
    let mut effects: Vec<Waiting> = here
        .into_iter()
        .filter(|w| matches!(w, Waiting::Effect { .. }))
        .collect();
    // A holder with two effects here is in the order twice: its lower kind first.
    effects.sort_by_key(|w| match w {
        Waiting::Effect { residual, .. } => residual.sub_order,
        _ => LAST,
    });
    for position in positions {
        let next = effects
            .iter()
            .position(|w| matches!(w, Waiting::Effect { position: at, .. } if *at == position));
        if let Some(i) = next {
            sorted.push(effects.remove(i));
        }
    }
    Ok(sorted)
}

fn act(battle: &mut Battle<'_>, waiting: Waiting) -> Result<(), StepError> {
    match waiting {
        Waiting::Weather => weather(battle),
        Waiting::Terrain => terrain(battle),
        Waiting::Effect {
            holder,
            effect,
            residual,
            ..
        } => {
            if effects::still_has(battle, holder, effect) {
                (residual.run)(battle, holder)?;
            }
            Ok(())
        }
        Waiting::Lasting { holder, name } => {
            let volatiles = battle.state.pokemon_mut(holder).volatiles_mut();
            if let Some(Some(turns)) = volatiles.get_mut(&name) {
                *turns -= 1;
                if *turns == 0 {
                    volatiles.remove(&name);
                }
            }
            Ok(())
        }
    }
}

fn weather(battle: &mut Battle<'_>) -> Result<(), StepError> {
    let Some(weather) = battle.state.weather.as_mut() else {
        return Ok(());
    };
    weather.turns -= 1;
    let id = weather.id;
    if weather.turns == 0 {
        battle.state.weather = None;
        battle.add(LineKind::Weather, vec![Arg::Text("none".into())]);
        // Showdown runs `WeatherChange` on everyone on the field. Nothing ported reacts.
        battle.count_moment(Question::WeatherOrder);
        return Ok(());
    }
    let args = vec![
        Arg::Effect(Effect::Condition(id)),
        Arg::Tag(Tag::Upkeep, None),
    ];
    battle.add(LineKind::Weather, args);
    let name = battle.count_moment(Question::EffectOrder);
    if id == ConditionId::new("sandstorm").expect("a condition") {
        sandstorm(battle, name)?;
    }
    // Showdown then checks for waiting effects. Nothing ported acts.
    battle.count_moment(Question::EffectOrder);
    Ok(())
}

/// A sandstorm hurts everyone on the field it can, fastest first.
fn sandstorm(battle: &mut Battle<'_>, name: crate::RollId) -> Result<(), StepError> {
    let sand_veil = AbilityId::new("sandveil").expect("an ability");
    let hurt: Vec<_> = battle
        .state
        .active()
        .into_iter()
        .filter(|(_, id)| {
            let pokemon = battle.state.pokemon(*id);
            let immune = pokemon
                .types()
                .iter()
                .any(|t| matches!(t, TypeName::Rock | TypeName::Ground | TypeName::Steel));
            pokemon.hp() > 0 && !immune && pokemon.ability() != sand_veil
        })
        .map(|(position, id)| (-battle.state.pokemon(id).recorded_speed(), position))
        .collect();
    let sandstorm = Effect::Condition(ConditionId::new("sandstorm").expect("a condition"));
    for position in battle.speed_sort(hurt, name)? {
        let id = battle.state.at(position).expect("it's on the field");
        let pokemon = battle.state.pokemon(id);
        let max = pokemon.stats().hp;
        let hp = pokemon.hp().saturating_sub((max / 16).max(1));
        if hp == 0 {
            return Err(StepError::Unported(Cow::Borrowed("fainting")));
        }
        battle.state.pokemon_mut(id).set_hp(hp);
        let args = vec![
            Arg::Pokemon(battle.pokemon_ref(id)),
            Arg::Hp(battle.hp_info(id)),
            Arg::Tag(Tag::From, Some(Box::new(Arg::Effect(sandstorm)))),
        ];
        battle.add_with_hp(id, LineKind::Damage, args);
        let sitrus = ItemId::new("sitrusberry").expect("an item");
        if battle.state.pokemon(id).item() == Some(sitrus) && hp <= max / 2 {
            return Err(StepError::Unported(Cow::Borrowed("item: Sitrus Berry")));
        }
    }
    Ok(())
}

fn terrain(battle: &mut Battle<'_>) -> Result<(), StepError> {
    let Some(terrain) = battle.state.terrain.as_mut() else {
        return Ok(());
    };
    let id = terrain.id;
    if id == MoveId::new("grassyterrain").expect("a move") {
        let hurt = battle
            .state
            .active()
            .iter()
            .any(|(_, p)| battle.state.pokemon(*p).hp() < battle.state.pokemon(*p).stats().hp);
        if hurt {
            return Err(StepError::Unported(Cow::Borrowed(
                "Grassy Terrain's healing",
            )));
        }
    }
    let Some(terrain) = battle.state.terrain.as_mut() else {
        return Ok(());
    };
    terrain.turns -= 1;
    if terrain.turns == 0 {
        battle.state.terrain = None;
        battle.add(LineKind::FieldEnd, vec![Arg::Effect(Effect::Move(id))]);
        // Showdown runs `TerrainChange` on everyone on the field. Nothing ported reacts.
        battle.count_moment(Question::TerrainOrder);
    }
    Ok(())
}
