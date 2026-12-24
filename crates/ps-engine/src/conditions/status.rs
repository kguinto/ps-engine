//! A Pokémon's status, such as paralysis: one at most, kept until something cures it,
//! including while the Pokémon is off the field.
//!
//! Showdown keeps a status's state like any condition's, and numbers it as it starts
//! (`numbering.rs`). Burn and paralysis keep nothing of their own. Toxic poison keeps how
//! many turns it has hurt for, which sets how much it hurts next, and sleep keeps how many
//! more moves it stops. Poison and freeze aren't ported. What each does is in its own file
//! (`paralysis.rs`, `conditions/burn.rs`, `conditions/toxic.rs`, `conditions/sleep.rs`);
//! only `state/writes/status.rs` changes a Pokémon's status, not
//! `conditions/lifecycle.rs`, whose operations are for the other conditions.

use serde::{Deserialize, Serialize};

use super::{ConditionKind, ConditionState};
use crate::effects::{Hooks, Residual};
use crate::{ConditionId, Effect, StatusId};

/// A status, with its own state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "id")]
pub enum Status {
    /// Burn: physical attacks do half damage, and it hurts at the end of each turn.
    #[serde(rename = "brn")]
    Burn(Burn),
    /// Paralysis: Speed halved, and a chance of not moving.
    #[serde(rename = "par")]
    Paralysis(Paralysis),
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
            Self::Paralysis(_) => StatusId::Par,
            Self::Sleep(_) => StatusId::Slp,
            Self::Toxic(_) => StatusId::Tox,
        }
    }

    /// What it does at the moments the event runner runs (`event_runner.rs`): nothing yet,
    /// as no ported status answers any of them. What a status does at other moments is
    /// worked out where they happen, such as burn's halving of damage (`damage.rs`).
    pub(crate) const fn events(self) -> &'static Hooks {
        match self {
            Self::Burn(_) | Self::Paralysis(_) | Self::Sleep(_) | Self::Toxic(_) => &Hooks::NONE,
        }
    }

    /// What it does at the end of the turn, if anything.
    pub(crate) const fn residual(self) -> Option<Residual> {
        match self {
            Self::Burn(_) => Some(super::burn::RESIDUAL),
            Self::Toxic(_) => Some(super::toxic::RESIDUAL),
            Self::Paralysis(_) | Self::Sleep(_) => None,
        }
    }

    /// The status for an id, as it starts, before its start handler sets anything, or
    /// `None` if the engine doesn't play it yet.
    pub(crate) const fn starting(id: StatusId) -> Option<Self> {
        match id {
            StatusId::Brn => Some(Self::Burn(Burn {})),
            StatusId::Par => Some(Self::Paralysis(Paralysis {})),
            StatusId::Slp => Some(Self::Sleep(Sleep {
                time: 0,
                start_time: 0,
            })),
            StatusId::Tox => Some(Self::Toxic(Toxic { stage: 0 })),
            StatusId::Frz | StatusId::Psn => None,
        }
    }
}

impl ConditionKind for Status {
    fn id(&self) -> &'static str {
        match self {
            Self::Burn(_) => "brn",
            Self::Paralysis(_) => "par",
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
pub struct Burn {}

/// Paralysis's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Paralysis {}

/// Sleep's state: Showdown's `time` and `startTime`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sleep {
    /// How many more times it will try to move before it wakes, counting the one it
    /// wakes on.
    pub time: u8,
    /// What `time` started at.
    pub start_time: u8,
}

/// Toxic poison's state: Showdown's `stage`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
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
        for id in [StatusId::Brn, StatusId::Par, StatusId::Slp, StatusId::Tox] {
            let status = Status::starting(id).unwrap();
            assert_eq!(status.status_id(), id);
            let json = serde_json::to_value(status).unwrap();
            assert_eq!(json["id"], status.id());
            assert_eq!(status.effect().name().as_str(), status.id());
            assert_eq!(serde_json::from_value::<Status>(json).unwrap(), status);
        }
        assert_eq!(Status::starting(StatusId::Frz), None);
        assert_eq!(Status::starting(StatusId::Psn), None);
        let toxic = serde_json::to_value(Status::Toxic(Toxic { stage: 3 })).unwrap();
        assert_eq!(toxic["stage"], 3);
    }
}
