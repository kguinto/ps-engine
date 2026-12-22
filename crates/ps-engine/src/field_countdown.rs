//! What the weather, terrain, Trick Room and Tailwind do at the end of the turn, in their
//! steps of it (`end_of_turn.rs`): count down, and end when they run out.
//!
//! The weather says it's still there, then makes every Pokémon on the field react to it,
//! which is its step's second moment for rolls (`end-1#2`), and checks for waiting
//! effects, its third. They react fastest first. A sandstorm takes a sixteenth of the HP
//! of each that isn't a Rock, Ground or Steel type and has neither Sand Veil nor Sand
//! Force; then each one's own effects react (Showdown's `onWeather`), as Solar Power
//! does in the sun. One knocked out faints once the weather is done (`faint.rs`). A
//! Pokémon that has a Sitrus Berry to eat stops the battle, as that isn't ported. So does
//! Grassy Terrain if anyone on the field with HP left could be healed by it.

use std::borrow::Cow;

use crate::battle::Battle;
use crate::effects;
use crate::trace::Holding;
use crate::{
    AbilityId, Arg, ConditionId, Effect, Handler, ItemId, LineKind, MoveId, PokemonId, Question,
    Remaining, RollId, SideId, StepError, Tag, TypeName,
};

pub(crate) fn weather(battle: &mut Battle<'_>) -> Result<(), StepError> {
    let Some(weather) = battle.state.weather else {
        return Ok(());
    };
    let id = weather.id;
    let left = count_down(weather.turns);
    battle.set_condition(Holding::Field, Effect::Condition(id).name(), left);
    if left == Remaining::Ended {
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
    react(battle, id, name)?;
    // Showdown then checks for waiting effects.
    battle.check_waiting()
}

/// Everyone on the field reacts to the weather, fastest first: a sandstorm hurts each it
/// can, then their own effects react, as Solar Power does in the sun.
fn react(battle: &mut Battle<'_>, weather: ConditionId, name: RollId) -> Result<(), StepError> {
    let sandstorm = ConditionId::new("sandstorm").expect("a condition");
    let reacting: Vec<_> = battle
        .state
        .active()
        .into_iter()
        .filter(|(_, id)| {
            let hurt = weather == sandstorm && hurt_by_sandstorm(battle, *id);
            let own = effects::of(battle, *id)
                .iter()
                .any(|(_, hooks)| hooks.weather.is_some());
            battle.state.pokemon(*id).hp() > 0 && (hurt || own)
        })
        .map(|(position, id)| (-battle.state.pokemon(id).recorded_speed(), position))
        .collect();
    for position in battle.speed_sort(reacting, name)? {
        let id = battle.state.at(position).expect("it's on the field");
        if weather == sandstorm && hurt_by_sandstorm(battle, id) {
            sandstorm_hurts(battle, id)?;
        }
        for (effect, hooks) in effects::of(battle, id) {
            if let Some(run) = hooks.weather
                && effects::still_has(battle, id, effect)
            {
                battle.trace_handler(effect, Holding::Pokemon(id), Handler::Weather);
                run(battle, id, weather)?;
            }
        }
    }
    Ok(())
}

/// Whether a sandstorm hurts a Pokémon: not a Rock, Ground or Steel type, and without
/// Sand Veil or Sand Force.
fn hurt_by_sandstorm(battle: &Battle<'_>, id: PokemonId) -> bool {
    let pokemon = battle.state.pokemon(id);
    let immune = pokemon
        .types()
        .iter()
        .any(|t| matches!(t, TypeName::Rock | TypeName::Ground | TypeName::Steel));
    let ability = pokemon.ability();
    let shielded = ["sandveil", "sandforce"]
        .iter()
        .any(|id| ability == AbilityId::new(id).expect("an ability"));
    pokemon.hp() > 0 && !immune && !shielded
}

/// A sandstorm takes a sixteenth of a Pokémon's HP.
fn sandstorm_hurts(battle: &mut Battle<'_>, id: PokemonId) -> Result<(), StepError> {
    let sandstorm = Effect::Condition(ConditionId::new("sandstorm").expect("a condition"));
    let pokemon = battle.state.pokemon(id);
    let max = pokemon.stats().hp;
    let hp = pokemon.hp().saturating_sub((max / 16).max(1));
    battle.set_hp(id, hp);
    if hp == 0 {
        battle.queue_faint(id);
    }
    let args = vec![
        Arg::Pokemon(battle.pokemon_ref(id)),
        Arg::Hp(battle.hp_info(id)),
        Arg::Tag(Tag::From, Some(Box::new(Arg::Effect(sandstorm)))),
    ];
    battle.add_with_hp(id, LineKind::Damage, args);
    let sitrus = ItemId::new("sitrusberry").expect("an item");
    if battle.state.pokemon(id).item() == Some(sitrus) && hp > 0 && hp <= max / 2 {
        return Err(StepError::Unported(Cow::Borrowed("item: Sitrus Berry")));
    }
    Ok(())
}

pub(crate) fn terrain(battle: &mut Battle<'_>) -> Result<(), StepError> {
    let Some(id) = battle.state.terrain().map(|terrain| terrain.id) else {
        return Ok(());
    };
    if id == MoveId::new("grassyterrain").expect("a move") {
        let hurt = battle.state.active().iter().any(|(_, p)| {
            let pokemon = battle.state.pokemon(*p);
            // Showdown heals no one out of HP.
            pokemon.hp() > 0 && pokemon.hp() < pokemon.stats().hp
        });
        if hurt {
            return Err(StepError::Unported(Cow::Borrowed(
                "Grassy Terrain's healing",
            )));
        }
    }
    let Some(terrain) = battle.state.terrain else {
        return Ok(());
    };
    let left = count_down(terrain.turns);
    battle.set_condition(Holding::Field, Effect::Move(id).name(), left);
    if left == Remaining::Ended {
        battle.add(LineKind::FieldEnd, vec![Arg::Effect(Effect::Move(id))]);
        // Showdown runs `TerrainChange` on everyone on the field. Nothing ported reacts.
        battle.count_moment(Question::TerrainOrder);
    }
    Ok(())
}

/// Trick Room counts down, and ends when it runs out.
pub(crate) fn trick_room(battle: &mut Battle<'_>) {
    let id = MoveId::new("trickroom").expect("a move");
    if let Some(&turns) = battle.state.field.get(&id) {
        let left = count_down(turns);
        battle.set_condition(Holding::Field, Effect::Move(id).name(), left);
        if left == Remaining::Ended {
            battle.add(LineKind::FieldEnd, vec![Arg::Effect(Effect::Move(id))]);
        }
    }
}

/// Tailwind on a side counts down, and ends when it runs out.
pub(crate) fn tailwind(battle: &mut Battle<'_>, side: SideId) {
    let id = MoveId::new("tailwind").expect("a move");
    if let Some(&turns) = battle.state.side(side).conditions.get(&id) {
        let left = count_down(turns);
        battle.set_condition(Holding::Side(side), Effect::Move(id).name(), left);
        if left == Remaining::Ended {
            let args = vec![Arg::Side(side), Arg::Effect(Effect::Move(id))];
            battle.add(LineKind::SideEnd, args);
        }
    }
}

/// How long something that had `turns` left has left after counting down one.
pub(crate) const fn count_down(turns: u8) -> Remaining {
    match turns.saturating_sub(1) {
        0 => Remaining::Ended,
        left => Remaining::Turns(left),
    }
}
