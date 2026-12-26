//! A condition's whole state as a change in the trace holds it ([`ConditionValue`]), and
//! how [`BattleState::apply`](crate::BattleState::apply) makes a change to a condition
//! again from it: one that starts or is passed on goes after the others, one that changes
//! or counts down is put in its place, and one that ends is taken away. Weather and
//! terrain, of which there's one each, are replaced. A Pokémon's status is set by the
//! caller, which can reach the Pokémon. It also says who Showdown lets see a change to
//! one, as its hooks say ([`ConditionValue::visibility`]).

use super::{
    ConditionKind, Conditions, EffectState, PseudoWeather, SideCondition, SlotCondition, Status,
    Terrain, Volatile, Weather, Writer,
};
use crate::trace::ConditionChange;
use crate::{BattleState, Holder, PokemonId, Visibility};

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

impl ConditionValue {
    /// Who Showdown lets see the condition: what its hooks say, or the log for a
    /// status, which always says so.
    pub(crate) const fn visibility(&self) -> Visibility {
        match self {
            Self::Weather(state) => state.condition.hooks().visibility,
            Self::Terrain(state) => state.condition.hooks().visibility,
            Self::PseudoWeather(state) => state.condition.hooks().visibility,
            Self::Side(state) => state.condition.hooks().visibility,
            Self::Slot(state) => state.condition.hooks().visibility,
            Self::Volatile(state) => state.condition.hooks().visibility,
            Self::Status(_) => Visibility::Log,
        }
    }
}

/// Makes a Pokémon's leaving the field again, which takes away its conditions.
pub(crate) fn left_field(state: &mut BattleState, pokemon: PokemonId) {
    state.left_field(pokemon, Writer::new());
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
            put(
                state.side_conditions_mut(side, Writer::new()),
                what,
                condition,
            );
        }
        (ConditionValue::Slot(condition), Holder::Slot(position)) => {
            put(
                state.slot_conditions_mut(position, Writer::new()),
                what,
                condition,
            );
        }
        (ConditionValue::Volatile(condition), Holder::Pokemon(pokemon)) => {
            put(
                state.volatiles_mut(pokemon.id, Writer::new()),
                what,
                condition,
            );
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conditions::Bounce;
    use crate::conditions::Charging;
    use crate::conditions::ChoiceLock;
    use crate::conditions::Counter;
    use crate::conditions::Dig;
    use crate::conditions::Dive;
    use crate::conditions::Flinch;
    use crate::conditions::Fly;
    use crate::conditions::Gem;
    use crate::conditions::LockOn;
    use crate::conditions::Metronome;
    use crate::conditions::PhantomForce;
    use crate::conditions::RevivalBlessing;
    use crate::conditions::Stall;
    use crate::conditions::StartOrder;
    use crate::conditions::Taunt;
    use crate::conditions::ThroatChop;
    use crate::conditions::Trapped;
    use crate::conditions::Trapper;
    use crate::conditions::TwoTurnMove;
    use crate::{MoveId, PokemonId, SideId};

    fn state<C>(condition: C) -> EffectState<C> {
        EffectState {
            condition,
            duration: None,
            order: StartOrder::NONE,
        }
    }

    /// Each silent condition is internal, and each whose handlers write a line is in the
    /// log.
    #[test]
    fn a_condition_says_who_sees_it() {
        let move_id = MoveId::new("bounce").unwrap();
        let foe = PokemonId {
            side: SideId::P2,
            index: 0,
        };
        let silent = [
            Volatile::Stall(Stall { counter: 3 }),
            Volatile::ChoiceLock(ChoiceLock { move_id }),
            Volatile::Metronome(Metronome::default()),
            Volatile::Counter(Counter::default()),
            Volatile::MirrorCoat(Counter::default()),
            Volatile::Gem(Gem {}),
            Volatile::Trapper(Trapper {}),
            Volatile::TwoTurnMove(TwoTurnMove {
                move_id,
                target: None,
            }),
            Volatile::Bounce(Bounce {}),
            Volatile::PhantomForce(PhantomForce {}),
            Volatile::Dig(Dig {}),
            Volatile::Dive(Dive {}),
            Volatile::Fly(Fly {}),
            Volatile::SolarBeam(Charging {}),
            Volatile::LockOn(LockOn { source: foe }),
        ];
        for condition in silent {
            let id = condition.id();
            let value = ConditionValue::Volatile(state(condition));
            assert_eq!(value.visibility(), Visibility::Internal, "{id}");
        }
        let revival = SlotCondition::RevivalBlessing(RevivalBlessing {});
        let value = ConditionValue::Slot(state(revival));
        assert_eq!(value.visibility(), Visibility::Internal);
        for condition in [
            Volatile::Flinch(Flinch {}),
            Volatile::ThroatChop(ThroatChop {}),
            Volatile::Taunt(Taunt {}),
            Volatile::Trapped(Trapped { source: foe }),
        ] {
            let id = condition.id();
            let value = ConditionValue::Volatile(state(condition));
            assert_eq!(value.visibility(), Visibility::Log, "{id}");
        }
        let weather = ConditionValue::Weather(state(Weather::RainDance));
        assert_eq!(weather.visibility(), Visibility::Log);
    }
}
