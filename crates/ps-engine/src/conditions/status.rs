//! A Pokémon's status, such as paralysis: one at most, kept until something cures it,
//! including while the Pokémon is off the field.
//!
//! Showdown keeps a status's state like any condition's, and numbers it as it starts
//! (`numbering.rs`). A status keeps its own state only if it needs some, such as how many
//! turns toxic poison has hurt for. What each does is in its own file in this folder, or
//! beside the others' effects; the status page says which are ported. Only
//! `state/writes/status.rs` changes a Pokémon's status, not `conditions/lifecycle.rs`,
//! whose operations are for the other conditions.

use serde::{Deserialize, Serialize};

use super::{ConditionKind, ConditionState};
use crate::effects::{Hooks, Residual};
use crate::{ConditionId, Effect, StatusId};

/// A status, with its own state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "id")]
#[non_exhaustive]
pub enum Status {
    /// Burn: physical attacks do half damage, and it hurts at the end of each turn.
    #[serde(rename = "brn")]
    Burn(Burn),
    /// Freeze: it can't move until it thaws.
    #[serde(rename = "frz")]
    Freeze(Freeze),
    /// Paralysis: Speed halved, and a chance of not moving.
    #[serde(rename = "par")]
    Paralysis(Paralysis),
    /// Poison: it hurts at the end of each turn.
    #[serde(rename = "psn")]
    Poison(Poison),
    /// Sleep: it can't move until it wakes.
    #[serde(rename = "slp")]
    Sleep(Sleep),
    /// Toxic poison: it hurts more at the end of each turn.
    #[serde(rename = "tox")]
    Toxic(Toxic),
}

impl Status {
    /// The status as a battle names it: its id.
    #[must_use]
    pub const fn status_id(self) -> StatusId {
        match self {
            Self::Burn(_) => StatusId::Brn,
            Self::Freeze(_) => StatusId::Frz,
            Self::Paralysis(_) => StatusId::Par,
            Self::Poison(_) => StatusId::Psn,
            Self::Sleep(_) => StatusId::Slp,
            Self::Toxic(_) => StatusId::Tox,
        }
    }

    /// What it does at the moments the event runner runs (`event_runner.rs`), such as
    /// paralysis's halving of Speed. What a status does at other moments is worked out
    /// where they happen, such as burn's halving of damage (`damage.rs`).
    pub(crate) const fn events(self) -> &'static Hooks {
        match self {
            Self::Freeze(_) => &super::freeze::EVENTS,
            Self::Paralysis(_) => &crate::paralysis::EVENTS,
            Self::Sleep(_) => &super::sleep::EVENTS,
            Self::Burn(_) | Self::Poison(_) | Self::Toxic(_) => &Hooks::NONE,
        }
    }

    /// What it does at the end of the turn, if anything.
    pub(crate) const fn residual(self) -> Option<Residual> {
        match self {
            Self::Burn(_) => Some(super::burn::RESIDUAL),
            Self::Poison(_) => Some(super::poison::RESIDUAL),
            Self::Toxic(_) => Some(super::toxic::RESIDUAL),
            Self::Freeze(_) | Self::Paralysis(_) | Self::Sleep(_) => None,
        }
    }

    /// The status for an id, as it starts, before its start handler sets anything.
    pub(crate) const fn starting(id: StatusId) -> Self {
        match id {
            StatusId::Brn => Self::Burn(Burn {}),
            StatusId::Frz => Self::Freeze(Freeze {
                time: 0,
                start_time: 0,
            }),
            StatusId::Par => Self::Paralysis(Paralysis {}),
            StatusId::Psn => Self::Poison(Poison {}),
            StatusId::Slp => Self::Sleep(Sleep {
                time: 0,
                start_time: 0,
            }),
            StatusId::Tox => Self::Toxic(Toxic { stage: 0 }),
        }
    }
}

impl ConditionKind for Status {
    fn id(&self) -> &'static str {
        match self {
            Self::Burn(_) => "brn",
            Self::Freeze(_) => "frz",
            Self::Paralysis(_) => "par",
            Self::Poison(_) => "psn",
            Self::Sleep(_) => "slp",
            Self::Toxic(_) => "tox",
        }
    }

    fn effect(&self) -> Effect {
        Effect::Condition(ConditionId::new(self.id()).expect("every status is a condition"))
    }
}

/// Burn's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Burn {}

/// Freeze's state, as Champions has it: Showdown's `time` and `startTime`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Freeze {
    /// How many more times it will try to move before it surely thaws, counting the one
    /// it thaws on.
    pub time: u8,
    /// What `time` started at.
    pub start_time: u8,
}

/// Paralysis's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Paralysis {}

/// Poison's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Poison {}

/// Sleep's state: Showdown's `time` and `startTime`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Sleep {
    /// How many more times it will try to move before it wakes, counting the one it
    /// wakes on.
    pub time: u8,
    /// What `time` started at.
    pub start_time: u8,
}

/// Toxic poison's state: Showdown's `stage`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Toxic {
    /// How many ends of turns it has hurt at since it started or its holder came in, up
    /// to 15. It hurts by this many sixteenths of its holder's maximum HP.
    pub stage: u8,
}

impl ConditionState for Burn {
    type Kind = Status;

    fn of(condition: &Status) -> Option<&Self> {
        match condition {
            Status::Burn(state) => Some(state),
            _ => None,
        }
    }
}

impl ConditionState for Freeze {
    type Kind = Status;

    fn of(condition: &Status) -> Option<&Self> {
        match condition {
            Status::Freeze(state) => Some(state),
            _ => None,
        }
    }
}

impl ConditionState for Poison {
    type Kind = Status;

    fn of(condition: &Status) -> Option<&Self> {
        match condition {
            Status::Poison(state) => Some(state),
            _ => None,
        }
    }
}

impl ConditionState for Paralysis {
    type Kind = Status;

    fn of(condition: &Status) -> Option<&Self> {
        match condition {
            Status::Paralysis(state) => Some(state),
            _ => None,
        }
    }
}

impl ConditionState for Sleep {
    type Kind = Status;

    fn of(condition: &Status) -> Option<&Self> {
        match condition {
            Status::Sleep(state) => Some(state),
            _ => None,
        }
    }
}

impl ConditionState for Toxic {
    type Kind = Status;

    fn of(condition: &Status) -> Option<&Self> {
        match condition {
            Status::Toxic(state) => Some(state),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statuses_are_named_as_showdown_names_them() {
        for id in [
            StatusId::Brn,
            StatusId::Frz,
            StatusId::Par,
            StatusId::Psn,
            StatusId::Slp,
            StatusId::Tox,
        ] {
            let status = Status::starting(id);
            assert_eq!(status.status_id(), id);
            let json = serde_json::to_value(status).unwrap();
            assert_eq!(json["id"], status.id());
            assert_eq!(status.effect().name().as_str(), status.id());
            assert_eq!(serde_json::from_value::<Status>(json).unwrap(), status);
        }
        let toxic = serde_json::to_value(Status::Toxic(Toxic { stage: 3 })).unwrap();
        assert_eq!(toxic["stage"], 3);
    }
}
