//! A condition's whole state as a change in the trace holds it ([`ConditionValue`]), and
//! how [`BattleState::apply`](crate::BattleState::apply) makes a change to a condition
//! again from it: one that starts or is passed on goes after the others, one that changes
//! or counts down is put in its place, and one that ends is taken away. Weather and
//! terrain, of which there's one each, are replaced. A Pokémon's status is set by the
//! caller, which can reach the Pokémon.

use super::{
    ConditionKind, Conditions, EffectState, PseudoWeather, SideCondition, SlotCondition, Status,
    Terrain, Volatile, Weather,
};
use crate::trace::ConditionChange;
use crate::{BattleState, Holder};

/// A condition's whole state, as [`Change::Condition`](crate::Change::Condition) holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ConditionValue {
    /// The weather.
    Weather(EffectState<Weather>),
    /// The terrain.
    Terrain(EffectState<Terrain>),
    /// A condition on the whole field, such as Trick Room.
    PseudoWeather(EffectState<PseudoWeather>),
    /// A condition on a side.
    Side(EffectState<SideCondition>),
    /// A condition on a slot.
    Slot(EffectState<SlotCondition>),
    /// A condition on a Pokémon.
    Volatile(EffectState<Volatile>),
    /// A Pokémon's status.
    Status(Status),
}

/// Makes a change to a condition other than a status again.
pub(crate) fn apply(
    state: &mut BattleState,
    on: Holder,
    what: ConditionChange,
    value: &ConditionValue,
) {
    let ended = what == ConditionChange::Ended;
    let field = &mut state.field;
    match (value, on) {
        (ConditionValue::Weather(weather), _) => {
            field.weather = (!ended).then(|| weather.clone());
        }
        (ConditionValue::Terrain(terrain), _) => {
            field.terrain = (!ended).then(|| terrain.clone());
        }
        (ConditionValue::PseudoWeather(condition), _) => {
            put(&mut field.pseudo_weather, what, condition);
        }
        (ConditionValue::Side(condition), Holder::Side(side)) => {
            put(state.side_conditions_mut(side), what, condition);
        }
        (ConditionValue::Slot(condition), Holder::Slot(position)) => {
            put(state.slot_conditions_mut(position), what, condition);
        }
        (ConditionValue::Volatile(condition), Holder::Pokemon(pokemon)) => {
            put(state.volatiles_mut(pokemon.id), what, condition);
        }
        (ConditionValue::Status(_), _) => unreachable!("the caller sets a status"),
        _ => unreachable!("a condition is on a holder of its kind"),
    }
}

fn put<C: ConditionKind + Clone>(
    conditions: &mut Conditions<C>,
    what: ConditionChange,
    state: &EffectState<C>,
) {
    let id = state.condition.id();
    match what {
        ConditionChange::Started | ConditionChange::Copied => conditions.push(state.clone()),
        ConditionChange::Ended => {
            conditions.remove(id);
        }
        ConditionChange::CountedDown | ConditionChange::Changed | ConditionChange::Restarted => {
            *conditions
                .find_mut(id)
                .expect("a condition that changes is there") = state.clone();
        }
    }
}
