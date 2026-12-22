//! A Pokémon's status, such as paralysis: one at most, kept until something cures it,
//! including while the Pokémon is off the field.
//!
//! Showdown keeps a status's state like any condition's, and numbers it as it starts
//! (`numbering.rs`). Only paralysis is ported; its state has nothing of its own. Sleep's
//! and toxic poison's counters will go in their variants.

use serde::{Deserialize, Serialize};

use super::{ConditionKind, ConditionState};
use crate::{ConditionId, Effect, StatusId};

/// A status, with its own state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "id")]
pub enum Status {
    /// Paralysis: Speed halved, and a chance of not moving.
    #[serde(rename = "par")]
    Paralysis(Paralysis),
}

impl Status {
    /// The status as a battle names it: its id.
    #[must_use]
    pub const fn status_id(self) -> StatusId {
        match self {
            Self::Paralysis(_) => StatusId::Par,
        }
    }

    /// The status for an id, as it starts, or `None` if the engine doesn't play it yet.
    pub(crate) const fn starting(id: StatusId) -> Option<Self> {
        match id {
            StatusId::Par => Some(Self::Paralysis(Paralysis {})),
            StatusId::Brn | StatusId::Frz | StatusId::Psn | StatusId::Slp | StatusId::Tox => None,
        }
    }
}

impl ConditionKind for Status {
    fn id(&self) -> &'static str {
        match self {
            Self::Paralysis(_) => "par",
        }
    }

    fn effect(&self) -> Effect {
        Effect::Condition(ConditionId::new(self.id()).expect("every status is a condition"))
    }
}

/// Paralysis's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Paralysis {}

impl ConditionState for Paralysis {
    type Kind = Status;

    fn of(condition: &Status) -> Option<&Self> {
        match condition {
            Status::Paralysis(state) => Some(state),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statuses_are_named_as_showdown_names_them() {
        let par = Status::starting(StatusId::Par).unwrap();
        assert_eq!(par.status_id(), StatusId::Par);
        assert_eq!(serde_json::to_value(par).unwrap()["id"], par.id());
        assert_eq!(par.effect().name().as_str(), "par");
        assert_eq!(Status::starting(StatusId::Slp), None);
    }
}
