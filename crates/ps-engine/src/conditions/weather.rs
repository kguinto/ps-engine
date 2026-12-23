//! What the four weathers do at the end of the turn, and when they end.
//!
//! Each counts down in step 1 of the end of the turn (`end_of_turn.rs`), and ends instead
//! of acting when it runs out: `-weather|none`, then Showdown runs `WeatherChange` on
//! everyone on the field, which nothing ported reacts to but which is a moment for rolls.
//! Otherwise it says it's still there, then makes every Pokémon on the field react to it,
//! the step's second moment for rolls (`end-1#2`), and checks for waiting effects, its
//! third.
//!
//! Only a sandstorm does anything to Pokémon: it takes a sixteenth of the HP of each that
//! isn't a Rock, Ground or Steel type and doesn't have Sand Veil, fastest first; one it
//! knocks out faints once the weather is done (`faint.rs`). A Pokémon that has a Sitrus
//! Berry to eat stops the battle, as that isn't ported.
//!
//! How long a weather lasts is worked out as it starts, from its setter's item
//! (`changes.rs`).

use std::borrow::Cow;

use super::{ConditionHooks, ConditionKind, ConditionResidual, Weather};
use crate::battle::Battle;
use crate::speed::{self, Precedence, Ranked};
use crate::trace::Holding;
use crate::{AbilityId, Arg, Effect, ItemId, LineKind, Question, RollId, StepError, Tag, TypeName};

/// What every weather does.
pub(super) const HOOKS: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: Some(ConditionResidual {
        order: Some(1),
        sub_order: 0,
        run: Some(upkeep),
        unported: None,
    }),
    end: Some(end),
    no_copy: false,
    drag_out: None,
};

/// The weather goes on: it says so, then acts on everyone on the field.
fn upkeep(battle: &mut Battle<'_>, _: Holding) -> Result<(), StepError> {
    let Some(weather) = battle.state.field.weather().map(|state| *state.condition()) else {
        return Ok(());
    };
    let args = vec![Arg::Effect(weather.effect()), Arg::Tag(Tag::Upkeep, None)];
    battle.add(LineKind::Weather, args);
    let name = battle.count_moment(Question::EffectOrder);
    if weather == Weather::Sandstorm {
        sandstorm(battle, name)?;
    } else {
        // Showdown runs `Weather` on everyone on the field. Only a sandstorm does anything.
        battle.trace_field_ties(name);
    }
    // Showdown then checks for waiting effects.
    battle.check_waiting()
}

/// The weather has run out.
fn end(battle: &mut Battle<'_>, _: Holding, _: Effect) {
    battle.add(LineKind::Weather, vec![Arg::Text("none".into())]);
    // Showdown runs `WeatherChange` on everyone on the field. Nothing ported reacts.
    let name = battle.count_moment(Question::WeatherOrder);
    battle.trace_field_ties(name);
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
    let sandstorm = Weather::Sandstorm.effect();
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
