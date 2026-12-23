//! Conditions on one Pokémon, which Showdown calls volatiles: they last only while it's
//! on the field, and go when it leaves.
//!
//! Showdown numbers each one's state as it starts if the Pokémon is on the field
//! ([`StartOrder`]), and keeps a Pokémon's in the order they started. Only the
//! conditions the engine plays are here. What each does is in the file of the move or
//! effect that makes it, or in its own under `conditions/` if several make it.

use serde::{Deserialize, Serialize};

#[cfg(doc)]
use super::StartOrder;
use super::{ConditionHooks, ConditionKind, ConditionState, choicelock, confusion, flinch, gem};
use crate::moves::{chillyreception, helpinghand, imprison};
use crate::{ConditionId, Effect, MoveId, recharge};

/// A condition on a Pokémon, named as Showdown names it, with its own state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "id", rename_all = "lowercase")]
pub enum Volatile {
    /// Chilly Reception's mark on its user before any move is used this turn.
    ChillyReception(ChillyReception),
    /// A Choice item's lock into the move its holder used.
    ChoiceLock(ChoiceLock),
    /// It's confused, and may hurt itself instead of moving.
    Confusion(Confusion),
    /// It flinched, and can't move this turn.
    Flinch(Flinch),
    /// It used up a gem, which makes its attacks stronger this turn.
    Gem(Gem),
    /// Its ally's Helping Hand, which makes its move stronger this turn.
    HelpingHand(HelpingHand),
    /// It used Imprison, which stops its foes using the moves it knows.
    Imprison(Imprison),
    /// It has to recharge after a move such as Hyper Beam.
    MustRecharge(MustRecharge),
}

impl Volatile {
    pub(super) const fn hooks(&self) -> &'static ConditionHooks {
        match self {
            Self::ChillyReception(_) => &chillyreception::CONDITION,
            Self::ChoiceLock(_) => &choicelock::HOOKS,
            Self::Confusion(_) => &confusion::HOOKS,
            Self::Flinch(_) => &flinch::HOOKS,
            Self::Gem(_) => &gem::HOOKS,
            Self::HelpingHand(_) => &helpinghand::CONDITION,
            Self::Imprison(_) => &imprison::CONDITION,
            Self::MustRecharge(_) => &recharge::CONDITION,
        }
    }
}

impl ConditionKind for Volatile {
    fn id(&self) -> &'static str {
        match self {
            Self::ChillyReception(_) => "chillyreception",
            Self::ChoiceLock(_) => "choicelock",
            Self::Confusion(_) => "confusion",
            Self::Flinch(_) => "flinch",
            Self::Gem(_) => "gem",
            Self::HelpingHand(_) => "helpinghand",
            Self::Imprison(_) => "imprison",
            Self::MustRecharge(_) => "mustrecharge",
        }
    }

    fn effect(&self) -> Effect {
        match self {
            Self::ChoiceLock(_)
            | Self::Confusion(_)
            | Self::Flinch(_)
            | Self::Gem(_)
            | Self::MustRecharge(_) => {
                Effect::Condition(ConditionId::new(self.id()).expect("a shared condition's id"))
            }
            Self::ChillyReception(_) | Self::HelpingHand(_) | Self::Imprison(_) => {
                Effect::Move(MoveId::new(self.id()).expect("a move's condition's id"))
            }
        }
    }
}

/// The Choice lock's state: the move its holder is locked into, which Showdown keeps
/// as `effectState.move`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChoiceLock {
    /// The move.
    #[serde(rename = "move")]
    pub move_id: MoveId,
}

/// Confusion's state: Showdown's `time`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Confusion {
    /// How many more times its holder will try to move before it's over, counting the
    /// one it ends on.
    pub time: u8,
}

/// Chilly Reception's mark's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChillyReception {}

/// Flinching's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Flinch {}

/// A gem's boost's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gem {}

/// Helping Hand's state: none of its own yet. Showdown keeps a multiplier, which grows
/// when it's used on the same Pokémon twice in a turn; that takes Instruct or Dancer,
/// which aren't ported.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HelpingHand {}

/// Imprison's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Imprison {}

/// Having to recharge: it has no state of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MustRecharge {}

impl ConditionState for ChillyReception {
    type Kind = Volatile;

    fn of(condition: &Volatile) -> Option<&Self> {
        match condition {
            Volatile::ChillyReception(state) => Some(state),
            _ => None,
        }
    }
}

impl ConditionState for ChoiceLock {
    type Kind = Volatile;

    fn of(condition: &Volatile) -> Option<&Self> {
        match condition {
            Volatile::ChoiceLock(state) => Some(state),
            _ => None,
        }
    }
}

impl ConditionState for Confusion {
    type Kind = Volatile;

    fn of(condition: &Volatile) -> Option<&Self> {
        match condition {
            Volatile::Confusion(state) => Some(state),
            _ => None,
        }
    }
}

impl ConditionState for Flinch {
    type Kind = Volatile;

    fn of(condition: &Volatile) -> Option<&Self> {
        match condition {
            Volatile::Flinch(state) => Some(state),
            _ => None,
        }
    }
}

impl ConditionState for Gem {
    type Kind = Volatile;

    fn of(condition: &Volatile) -> Option<&Self> {
        match condition {
            Volatile::Gem(state) => Some(state),
            _ => None,
        }
    }
}

impl ConditionState for HelpingHand {
    type Kind = Volatile;

    fn of(condition: &Volatile) -> Option<&Self> {
        match condition {
            Volatile::HelpingHand(state) => Some(state),
            _ => None,
        }
    }
}

impl ConditionState for Imprison {
    type Kind = Volatile;

    fn of(condition: &Volatile) -> Option<&Self> {
        match condition {
            Volatile::Imprison(state) => Some(state),
            _ => None,
        }
    }
}

impl ConditionState for MustRecharge {
    type Kind = Volatile;

    fn of(condition: &Volatile) -> Option<&Self> {
        match condition {
            Volatile::MustRecharge(state) => Some(state),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_showdowns_and_saved_as_such() {
        let lock = MoveId::new("closecombat").unwrap();
        for volatile in [
            Volatile::ChillyReception(ChillyReception {}),
            Volatile::ChoiceLock(ChoiceLock { move_id: lock }),
            Volatile::Confusion(Confusion { time: 3 }),
            Volatile::Flinch(Flinch {}),
            Volatile::Gem(Gem {}),
            Volatile::HelpingHand(HelpingHand {}),
            Volatile::Imprison(Imprison {}),
            Volatile::MustRecharge(MustRecharge {}),
        ] {
            let json = serde_json::to_value(&volatile).unwrap();
            assert_eq!(json["id"], volatile.id());
            assert_eq!(volatile.effect().name().as_str(), volatile.id());
            assert_eq!(serde_json::from_value::<Volatile>(json).unwrap(), volatile);
        }
        let json =
            serde_json::to_value(Volatile::ChoiceLock(ChoiceLock { move_id: lock })).unwrap();
        assert_eq!(json["move"], "closecombat");
    }
}
