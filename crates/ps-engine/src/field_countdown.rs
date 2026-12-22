//! What the weather, terrain, Trick Room and Tailwind do at the end of the turn, in their
//! steps of it (`end_of_turn.rs`): count down, and end when they run out.
//!
//! The weather says it's still there, then makes every Pokémon on the field react to it,
//! which is its step's second moment for rolls (`end-1#2`), and checks for waiting
//! effects, its third. Only a sandstorm does anything to Pokémon: it takes a sixteenth of
//! the HP of each that isn't a Rock, Ground or Steel type and doesn't have Sand Veil,
//! fastest first; one it knocks out faints once the weather is done (`faint.rs`). A
//! Pokémon that has a Sitrus Berry to eat stops the battle, as that isn't ported. So does
//! Grassy Terrain if anyone on the field with HP left could be healed by it.

use std::borrow::Cow;

use crate::battle::Battle;
use crate::speed::{self, Precedence, Ranked};
use crate::trace::Holding;
use crate::{
    AbilityId, Arg, ConditionId, Effect, ItemId, LineKind, MoveId, Question, Remaining, RollId,
    SideId, StepError, Tag, TypeName,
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
        let name = battle.count_moment(Question::WeatherOrder);
        battle.trace_field_ties(name);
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
    } else {
        // Showdown runs `Weather` on everyone on the field. Only a sandstorm does anything.
        battle.trace_field_ties(name);
    }
    // Showdown then checks for waiting effects.
    battle.check_waiting()
}

/// A sandstorm hurts everyone on the field it can, fastest first.
fn sandstorm(battle: &mut Battle<'_>, name: RollId) -> Result<(), StepError> {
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
        .map(|(position, id)| {
            let speed = battle.state.pokemon(id).recorded_speed();
            Ranked::new(Precedence::speed(speed), position)
        })
        .collect();
    // Showdown sorts everyone on the field, so it meets ties between those the
    // sandstorm can't hurt too.
    if !speed::has_tie(&hurt) {
        battle.trace_field_ties(name);
    }
    let sandstorm = Effect::Condition(ConditionId::new("sandstorm").expect("a condition"));
    for position in battle.speed_sort(hurt, name)? {
        let id = battle.state.at(position).expect("it's on the field");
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
        let name = battle.count_moment(Question::TerrainOrder);
        battle.trace_field_ties(name);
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
