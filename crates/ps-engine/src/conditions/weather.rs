//! What the four weathers do at the end of the turn, and when they end.
//!
//! Each counts down in step 1 of the end of the turn (`end_of_turn.rs`), and ends instead
//! of acting when it runs out: `-weather|none`, then Showdown runs `WeatherChange` on
//! everyone on the field (`weather_change.rs`), as Forecast reacts to.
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
//! (`effective_weather.rs`). Showdown's rain and sun still run the reaction, with every
//! handler skipped, and the check for waiting effects after it, so their moments and ties
//! are still there; a sandstorm and snow skip both, as they react only while they're the
//! weather in effect (their `isWeather` in `onFieldResidual`).
//!
//! The sun also keeps a Pokémon from being frozen: its `onImmunity`, which the event
//! runner runs from its hook table ([`SUN_EVENTS`]) as a status is about to start
//! (`set_status.rs`).

use super::{ConditionHooks, ConditionKind, ConditionResidual, Weather};
use crate::Visibility;
use crate::arithmetic::hp_share;
use crate::battle::Battle;
use crate::effects::{self, Hooks};
use crate::speed::{Precedence, Ranked};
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
    if !reacts_while_suppressed(weather) && !battle.weather_in_effect(weather) {
        return Ok(());
    }
    let name = battle.count_moment(Question::EffectOrder);
    react(battle, weather, name)?;
    // Showdown then checks for waiting effects.
    battle.check_waiting()
}

/// Whether Showdown runs a weather's reaction, and the check for waiting effects after
/// it, even while Cloud Nine suppresses it: rain and sun do, a sandstorm and snow don't.
const fn reacts_while_suppressed(weather: Weather) -> bool {
    matches!(weather, Weather::RainDance | Weather::SunnyDay)
}

/// The weather has run out. Everyone then reacts to the change, which can fail, so
/// counting down runs it (`countdown.rs`).
fn end(battle: &mut Battle<'_>, _: Bearer, _: Effect) {
    battle.add(LineKind::Weather, vec![Arg::Text("none".into())]);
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
/// Showdown sorts every active Pokémon that hasn't fainted, whether or not it reacts, so
/// once anyone reacts they're all sorted here too: the roll then lists every order of
/// each tied group, with Showdown's odds, and takes as many numbers from a list as
/// Showdown's shuffle does, though where a Pokémon that doesn't react goes changes
/// nothing. When nobody reacts, no order can change anything, so the ties are only
/// traced. While Cloud Nine suppresses rain or sun, Showdown still sorts everyone, but
/// skips every handler (`effective_weather.rs`), so nobody reacts; a suppressed sandstorm
/// or snow doesn't get here ([`upkeep`]).
fn react(battle: &mut Battle<'_>, weather: Weather, name: RollId) -> Result<(), StepError> {
    let sand = weather == Weather::Sandstorm;
    let suppressed = battle.suppressing_weather();
    // Everyone on the field that hasn't fainted, by recorded speed, as Showdown sorts
    // them whether or not they react, and those that react, found before anyone does.
    let mut reacting = Vec::new();
    let mut field = Vec::new();
    for (position, id) in battle.state.active() {
        if battle.fainted(id) {
            continue;
        }
        let own = effects::of(battle, id)
            .iter()
            .any(|(_, hooks)| hooks.weather.is_some());
        if !suppressed
            && battle.state.pokemon(id).hp() > 0
            && ((sand && hurt_ahead(battle, id)) || own)
        {
            reacting.push(position);
        }
        let speed = battle.state.pokemon(id).recorded_speed();
        field.push(Ranked::new(Precedence::speed(speed), position));
    }
    if reacting.is_empty() {
        battle.trace_field_ties(name);
        return Ok(());
    }
    for position in battle.speed_sort(field, name)? {
        if !reacting.contains(&position) {
            continue;
        }
        let id = battle.state.at(position).expect("it's on the field");
        if sand && hurt_by_sandstorm(battle, id)? {
            sandstorm_hurts(battle, id)?;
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

/// A sandstorm takes a sixteenth of a Pokémon's HP, through the `Damage` event, as
/// Magic Guard stops it (`hp_loss.rs`).
fn sandstorm_hurts(battle: &mut Battle<'_>, id: PokemonId) -> Result<(), StepError> {
    let max = battle.state.pokemon(id).stats().hp;
    battle.damage_by_weather(id, hp_share(max, 1, 16), Weather::Sandstorm.effect())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::state::BattleState;
    use crate::trace::{Holder, TraceEvent};
    use crate::{
        AbilityId, Odds, Position, RollRecord, RollValue, Rolls, SideId, Slot, sample_battle,
    };

    /// The sample battle, with p1a, p1b, p2a and p2b given the recorded speeds `speeds`,
    /// in that order, and each of `holders` given Ice Body, and the ids of the Pokémon in
    /// those places.
    fn field_at(speeds: [i32; 4], holders: &[usize]) -> (BattleState, [PokemonId; 4]) {
        let (mut state, ids) = sample_battle::at_speeds("leftovers", speeds);
        let ice_body = AbilityId::new("icebody").unwrap();
        for &holder in holders {
            state.pokemon_for_test(ids[holder]).set_ability(ice_body);
        }
        (state, ids)
    }

    /// The position of `side` and `slot`.
    fn at(side: SideId, slot: Slot) -> Position {
        Position::new(side, slot)
    }

    /// A tie traced: the groups tied, and whether it was rolled.
    type Tie = (Vec<Vec<Position>>, bool);

    /// Everyone on the field reacts to `weather` on `state`, with their order set to
    /// `chosen`, if given. Gives back the Pokémon whose handlers ran, in order, the rolls
    /// taken, the ties traced, each with whether it was rolled, and the state after.
    fn react_to(
        state: &BattleState,
        weather: Weather,
        chosen: Option<RollValue>,
    ) -> (Vec<PokemonId>, Vec<RollRecord>, Vec<Tie>, BattleState) {
        let name =
            Battle::new(state, Rolls::likeliest(), false).count_moment(Question::EffectOrder);
        let chosen: BTreeMap<_, _> = chosen.map(|value| (name, value)).into_iter().collect();
        let rolls = Rolls {
            chosen: &chosen,
            ..Rolls::likeliest()
        };
        let mut battle = Battle::new(state, rolls, true);
        battle.start_weather(weather, 5);
        assert_eq!(battle.count_moment(Question::EffectOrder), name);
        react(&mut battle, weather, name).unwrap();
        assert!(battle.dice.records().iter().all(|record| record.chosen));
        let rolled = battle.dice.records().to_vec();
        let mut ran = Vec::new();
        let mut ties = Vec::new();
        for event in std::mem::take(&mut battle.recorder).finish() {
            match event {
                TraceEvent::Handler {
                    holder: Holder::Pokemon(pokemon),
                    handler: Handler::Weather,
                    ..
                } => ran.push(pokemon.id),
                TraceEvent::Tie {
                    name: tied_at,
                    tied,
                    rolled,
                    ..
                } if tied_at == name => ties.push((tied, rolled)),
                _ => {}
            }
        }
        (ran, rolled, ties, battle.state.clone())
    }

    #[test]
    fn everyone_on_the_field_is_sorted_though_only_some_react() {
        // All four tie on Speed, and only p1a and p2b have Ice Body: Showdown shuffles
        // all four, so the roll lists every order of the four, and the order set by name
        // puts p2b first.
        let (state, [p1a, _, _, p2b]) = field_at([100; 4], &[0, 3]);
        let order = vec![
            at(SideId::P2, Slot::B),
            at(SideId::P1, Slot::B),
            at(SideId::P2, Slot::A),
            at(SideId::P1, Slot::A),
        ];
        let chosen = Some(RollValue::Order(order.clone()));
        let (ran, rolled, _, _) = react_to(&state, Weather::Snowscape, chosen);
        assert_eq!(ran, vec![p2b, p1a]);
        let [record] = rolled.as_slice() else {
            panic!("one roll, not {rolled:?}");
        };
        assert_eq!(record.value, RollValue::Order(order));
        assert_eq!(
            record.default,
            RollValue::Order(vec![
                at(SideId::P1, Slot::A),
                at(SideId::P1, Slot::B),
                at(SideId::P2, Slot::A),
                at(SideId::P2, Slot::B),
            ])
        );
        assert_eq!(record.options.len(), 24);
        let odds = Odds {
            numerator: 1,
            denominator: 24,
        };
        assert!(record.options.iter().all(|option| option.odds == odds));
        // One number for each place but the last, as Showdown's shuffle of four takes.
        assert_eq!(record.numbers.len(), 3);
    }

    #[test]
    fn a_tie_only_among_those_that_dont_react_is_rolled_too() {
        // p1a has Ice Body and is fastest; the other three tie on Speed: Showdown still
        // shuffles them, so the roll is made, with every order of the three, and a value
        // naming them is taken.
        let (state, [p1a, ..]) = field_at([200, 100, 100, 100], &[0]);
        let order = vec![
            at(SideId::P2, Slot::B),
            at(SideId::P1, Slot::B),
            at(SideId::P2, Slot::A),
        ];
        let chosen = Some(RollValue::Order(order.clone()));
        let (ran, rolled, ties, _) = react_to(&state, Weather::Snowscape, chosen);
        assert_eq!(ran, vec![p1a]);
        let [record] = rolled.as_slice() else {
            panic!("one roll, not {rolled:?}");
        };
        assert_eq!(record.value, RollValue::Order(order));
        assert_eq!(record.options.len(), 6);
        assert_eq!(record.numbers.len(), 2);
        let group = vec![
            at(SideId::P1, Slot::B),
            at(SideId::P2, Slot::A),
            at(SideId::P2, Slot::B),
        ];
        assert_eq!(ties, vec![(vec![group], true)]);
    }

    #[test]
    fn pokemon_a_sandstorm_hurts_are_shuffled_with_those_it_doesnt() {
        // All four tie on Speed, and the sandstorm hurts only the two Snorlax, as the
        // Garchomp are Ground types: Showdown shuffles all four, and the order set by
        // name has p2a hurt first.
        let (state, [p1a, _, p2a, _]) = field_at([100; 4], &[]);
        let order = vec![
            at(SideId::P2, Slot::B),
            at(SideId::P2, Slot::A),
            at(SideId::P1, Slot::B),
            at(SideId::P1, Slot::A),
        ];
        let chosen = Some(RollValue::Order(order.clone()));
        let (_, rolled, _, after) = react_to(&state, Weather::Sandstorm, chosen);
        let [record] = rolled.as_slice() else {
            panic!("one roll, not {rolled:?}");
        };
        assert_eq!(record.value, RollValue::Order(order));
        assert_eq!(record.options.len(), 24);
        assert_eq!(record.numbers.len(), 3);
        for id in [p1a, p2a] {
            let pokemon = after.pokemon(id);
            assert!(pokemon.hp() < pokemon.stats().hp);
        }
    }

    /// Whether `weather`'s upkeep, with p1a given Cloud Nine, goes on past its message:
    /// whether it counts moments of its own, so that the next one counted after it isn't
    /// the first.
    fn reacts_under_cloud_nine(weather: Weather) -> bool {
        let (mut state, [p1a, ..]) = field_at([400, 300, 200, 100], &[]);
        let cloud_nine = AbilityId::new("cloudnine").unwrap();
        state.pokemon_for_test(p1a).set_ability(cloud_nine);
        let first =
            Battle::new(&state, Rolls::likeliest(), false).count_moment(Question::EffectOrder);
        let mut battle = Battle::new(&state, Rolls::likeliest(), false);
        battle.start_weather(weather, 5);
        assert!(battle.suppressing_weather());
        upkeep(&mut battle, Bearer::Field).unwrap();
        battle.count_moment(Question::EffectOrder) != first
    }

    #[test]
    fn only_rain_and_sun_react_under_cloud_nine() {
        // Showdown's rain and sun run the Weather event and the check for waiting effects
        // after it while suppressed; a sandstorm and snow run neither.
        assert!(reacts_under_cloud_nine(Weather::RainDance));
        assert!(reacts_under_cloud_nine(Weather::SunnyDay));
        assert!(!reacts_under_cloud_nine(Weather::Sandstorm));
        assert!(!reacts_under_cloud_nine(Weather::Snowscape));
    }

    #[test]
    fn a_tie_with_nobody_reacting_is_traced_but_not_rolled() {
        // All four tie on Speed and nobody reacts to snow: no order can change anything,
        // so the tie is only traced.
        let (state, _) = field_at([100; 4], &[]);
        let (ran, rolled, ties, _) = react_to(&state, Weather::Snowscape, None);
        assert!(ran.is_empty());
        assert!(rolled.is_empty());
        let everyone = vec![
            at(SideId::P1, Slot::A),
            at(SideId::P1, Slot::B),
            at(SideId::P2, Slot::A),
            at(SideId::P2, Slot::B),
        ];
        assert_eq!(ties, vec![(vec![everyone], false)]);
    }
}
