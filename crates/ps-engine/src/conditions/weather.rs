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
//! a Rock, Ground or Steel type and that no effect makes immune, as Sand Veil does (the
//! `Immunity` event, `status_immunity.rs`); then each one's abilities and items react
//! (Showdown's `onWeather`), as Solar Power does in the sun.
//! Showdown puts the weather between a Pokémon's own conditions (sub-order 2), which
//! would react before it, and its ability and item (7 and 8), but none of those
//! conditions reacts to weather. One knocked out faints once the weather is done
//! (`faint.rs`). A Sitrus Berry is eaten in the check for waiting effects afterwards.
//!
//! How long a weather lasts is worked out as it starts, from its setter's item
//! (`changes.rs`).
//!
//! While a Pokémon with Cloud Nine is on the field, a weather still counts down, says it's
//! still there and ends, but does nothing else, and nobody reacts to it
//! (`effective_weather.rs`).
//!
//! The sun also keeps a Pokémon from being frozen: its `onImmunity`, which the event
//! runner runs from its hook table ([`SUN_EVENTS`]) as a status is about to start
//! (`set_status.rs`).

use super::{ConditionHooks, ConditionKind, ConditionResidual, Weather};
use crate::Visibility;
use crate::arithmetic::hp_share;
use crate::battle::Battle;
use crate::effects::{self, Hooks};
use crate::speed::{self, Precedence, Ranked};
use crate::status_immunity::{self, Immunity, ImmunityTo};
use crate::trace::Bearer;
use crate::{
    Arg, Effect, Handler, LineKind, PokemonId, Question, RollId, StatusId, StepError, Tag, TypeName,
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
    battle.weather_changed();
}

impl Battle<'_> {
    /// Showdown's `eachEvent('WeatherChange')`, run as a weather starts or ends, and as
    /// Cloud Nine starts or ends: everyone on the field reacts. Nothing ported reacts,
    /// but Showdown sorts everyone, so it's a moment for rolls.
    pub(crate) fn weather_changed(&mut self) {
        let name = self.count_moment(Question::WeatherOrder);
        self.trace_field_ties(name);
    }
}

/// Everyone on the field reacts to the weather, fastest first (Showdown's `Weather`
/// event): a sandstorm hurts each it can, then their abilities and items react, as Solar
/// Power does in the sun.
///
/// Showdown runs it with `eachEvent`, which sorts the Pokémon on the field by recorded
/// speed with `speedSort`, a sort of Pokémon rather than of handlers, then runs the event
/// on each in turn. So it's sorted here as Pokémon are, not by the event runner. On one
/// Pokémon the weather's own handler (sub-order 5) comes before its ability's (7) and
/// item's (8), which never tie.
///
/// While Cloud Nine suppresses the weather, Showdown still sorts everyone, but skips
/// every handler (`effective_weather.rs`), so nobody reacts.
fn react(battle: &mut Battle<'_>, weather: Weather, name: RollId) -> Result<(), StepError> {
    let sand = weather == Weather::Sandstorm;
    let suppressed = battle.suppressing_weather();
    let reacting: Vec<_> = battle
        .state
        .active()
        .into_iter()
        .filter(|_| !suppressed)
        .filter(|(_, id)| {
            let own = effects::of(battle, *id)
                .iter()
                .any(|(_, hooks)| hooks.weather.is_some());
            battle.state.pokemon(*id).hp() > 0 && ((sand && hurt_ahead(battle, *id)) || own)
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
        if sand && hurt_by_sandstorm(battle, id)? {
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

/// Whether a sandstorm hurts a Pokémon: it has HP left, isn't a Rock, Ground or Steel
/// type, and no effect makes it immune, as Showdown's `spreadDamage` asks
/// `runStatusImmunity`.
fn hurt_by_sandstorm(battle: &mut Battle<'_>, id: PokemonId) -> Result<bool, StepError> {
    if !hurt_by_types(battle, id) {
        return Ok(false);
    }
    Ok(!status_immunity::made_immune(
        battle,
        id,
        ImmunityTo::Sandstorm,
    )?)
}

/// Whether a sandstorm will hurt a Pokémon, asked before it hurts anyone, so the
/// `Immunity` event isn't run (nor traced) twice.
fn hurt_ahead(battle: &Battle<'_>, id: PokemonId) -> bool {
    hurt_by_types(battle, id) && !status_immunity::immune_ahead(battle, id, ImmunityTo::Sandstorm)
}

/// Whether a Pokémon has HP left and its types don't keep a sandstorm from hurting it:
/// Rock, Ground and Steel types are immune.
fn hurt_by_types(battle: &Battle<'_>, id: PokemonId) -> bool {
    let pokemon = battle.state.pokemon(id);
    let immune = pokemon
        .types()
        .iter()
        .any(|t| matches!(t, TypeName::Rock | TypeName::Ground | TypeName::Steel));
    pokemon.hp() > 0 && !immune
}

/// What the sun does at the moments the event runner runs: its `onImmunity`, which keeps
/// a Pokémon from being frozen. Showdown's event runner skips it while Cloud Nine
/// suppresses the weather (`effective_weather.rs`), so it does nothing then. Showdown
/// also asks whether the weather is in effect for the Pokémon, which only Utility
/// Umbrella would change, and it isn't in Champions.
pub(super) const SUN_EVENTS: Hooks = Hooks {
    immunity: Some(Immunity {
        priority: 0,
        run: |battle, _, _, to| {
            to == ImmunityTo::Status(StatusId::Frz) && !battle.suppressing_weather()
        },
    }),
    ..Hooks::NONE
};

/// A sandstorm takes a sixteenth of a Pokémon's HP.
fn sandstorm_hurts(battle: &mut Battle<'_>, id: PokemonId) {
    let sandstorm = Weather::Sandstorm.effect();
    let pokemon = battle.state.pokemon(id);
    let max = pokemon.stats().hp;
    let before = pokemon.hp();
    let hp = u32::from(before).saturating_sub(hp_share(max, 1, 16));
    let hp = u16::try_from(hp).expect("it's less than it had");
    battle.set_hp(id, hp);
    battle.note_hurt(id, u32::from(before - hp));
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
