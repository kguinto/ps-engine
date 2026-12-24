//! What the four weathers do at the end of the turn, and when they end.
//!
//! Each counts down in step 1 of the end of the turn (`end_of_turn.rs`), and ends instead
//! of acting when it runs out: `-weather|none`, then Showdown runs `WeatherChange` on
//! everyone on the field, which nothing ported reacts to but which is a moment for rolls.
//! Otherwise it says it's still there, then makes every Pokémon on the field react to it,
//! the step's second moment for rolls (`end-1#2`), and checks for waiting effects, its
//! third.
//!
//! They react fastest first. A sandstorm takes a sixteenth of the HP of each that isn't
//! a Rock, Ground or Steel type and has neither Sand Veil nor Sand Force; then each one's
//! abilities and items react (Showdown's `onWeather`), as Solar Power does in the sun.
//! Showdown puts the weather between a Pokémon's own conditions (sub-order 2), which
//! would react before it, and its ability and item (7 and 8), but none of those
//! conditions reacts to weather. One knocked out faints once the weather is done
//! (`faint.rs`). A Sitrus Berry is eaten in the check for waiting effects afterwards.
//!
//! How long a weather lasts is worked out as it starts, from its setter's item
//! (`changes.rs`).

use super::{ConditionHooks, ConditionKind, ConditionResidual, Weather};
use crate::Visibility;
use crate::arithmetic::hp_share;
use crate::battle::Battle;
use crate::effects;
use crate::speed::{self, Precedence, Ranked};
use crate::trace::Bearer;
use crate::{
    AbilityId, Arg, Effect, Handler, LineKind, PokemonId, Question, RollId, StepError, Tag,
    TypeName,
};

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
    visibility: Visibility::Log,
    drag_out: None,
};

/// The weather goes on: it says so, then acts on everyone on the field.
fn upkeep(battle: &mut Battle<'_>, _: Bearer) -> Result<(), StepError> {
    let Some(weather) = battle.state.field.weather().map(|state| *state.condition()) else {
        return Ok(());
    };
    let args = vec![Arg::Effect(weather.effect()), Arg::Tag(Tag::Upkeep, None)];
    battle.add(LineKind::Weather, args);
    let name = battle.count_moment(Question::EffectOrder);
    react(battle, weather, name)?;
    // Showdown then checks for waiting effects.
    battle.check_waiting()
}

/// The weather has run out.
fn end(battle: &mut Battle<'_>, _: Bearer, _: Effect) {
    battle.add(LineKind::Weather, vec![Arg::Text("none".into())]);
    // Showdown runs `WeatherChange` on everyone on the field. Nothing ported reacts.
    let name = battle.count_moment(Question::WeatherOrder);
    battle.trace_field_ties(name);
}

/// Everyone on the field reacts to the weather, fastest first (Showdown's `Weather`
/// event): a sandstorm hurts each it can, then their abilities and items react, as Solar
/// Power does in the sun.
fn react(battle: &mut Battle<'_>, weather: Weather, name: RollId) -> Result<(), StepError> {
    let sand = weather == Weather::Sandstorm;
    let reacting: Vec<_> = battle
        .state
        .active()
        .into_iter()
        .filter(|(_, id)| {
            let own = effects::of(battle, *id)
                .iter()
                .any(|(_, hooks)| hooks.weather.is_some());
            battle.state.pokemon(*id).hp() > 0 && ((sand && hurt_by_sandstorm(battle, *id)) || own)
        })
        .map(|(position, id)| {
            let speed = battle.state.pokemon(id).recorded_speed();
            Ranked::new(Precedence::speed(speed), position)
        })
        .collect();
    // Showdown sorts everyone on the field, so it meets ties between those that don't
    // react too.
    if !speed::has_tie(&reacting) {
        battle.trace_field_ties(name);
    }
    for position in battle.speed_sort(reacting, name)? {
        let id = battle.state.at(position).expect("it's on the field");
        if sand && hurt_by_sandstorm(battle, id) {
            sandstorm_hurts(battle, id);
        }
        for (effect, hooks) in effects::of(battle, id) {
            if let Some(run) = hooks.weather
                && effects::still_has(battle, id, effect)
            {
                battle.trace_handler(effect, Bearer::Pokemon(id), Handler::Weather);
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
fn sandstorm_hurts(battle: &mut Battle<'_>, id: PokemonId) {
    let sandstorm = Weather::Sandstorm.effect();
    let pokemon = battle.state.pokemon(id);
    let max = pokemon.stats().hp;
    let hp = u32::from(pokemon.hp()).saturating_sub(hp_share(max, 1, 16));
    let hp = u16::try_from(hp).expect("it's less than it had");
    battle.set_hp(id, hp);
    if hp == 0 {
        battle.queue_faint(id);
    }
    let args = vec![
        battle.pokemon_arg(id),
        Arg::Hp(battle.hp_info(id)),
        Arg::from_effect(sandstorm),
    ];
    battle.add_with_hp(id, LineKind::Damage, args);
}
