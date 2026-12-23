//! Conditions on one side of the field, such as Tailwind.
//!
//! Showdown numbers each one's state as it starts ([`StartOrder`]), and keeps a side's in
//! the order they started, which is the order it finds their handlers in. Only the
//! conditions the engine plays are here; what each does is in its move's file.

use serde::{Deserialize, Serialize};

#[cfg(doc)]
use super::StartOrder;
use super::{ConditionHooks, ConditionKind, ConditionState};
use crate::moves::{lightscreen, reflect, safeguard, tailwind};
use crate::{Effect, MoveId};

/// A condition on a side, named by the move that makes it, with its own state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "id", rename_all = "lowercase")]
pub enum SideCondition {
    /// Light Screen, which weakens special attacks on the side.
    LightScreen(LightScreen),
    /// Reflect, which weakens physical attacks on the side.
    Reflect(Reflect),
    /// Safeguard, which keeps foes from giving the side a status.
    Safeguard(Safeguard),
    /// Tailwind, which doubles the side's Speed.
    Tailwind(Tailwind),
}

impl SideCondition {
    pub(super) const fn hooks(&self) -> &'static ConditionHooks {
        match self {
            Self::LightScreen(_) => &lightscreen::CONDITION,
            Self::Reflect(_) => &reflect::CONDITION,
            Self::Safeguard(_) => &safeguard::CONDITION,
            Self::Tailwind(_) => &tailwind::CONDITION,
        }
    }
}

impl ConditionKind for SideCondition {
    fn id(&self) -> &'static str {
        match self {
            Self::LightScreen(_) => "lightscreen",
            Self::Reflect(_) => "reflect",
            Self::Safeguard(_) => "safeguard",
            Self::Tailwind(_) => "tailwind",
        }
    }

    fn effect(&self) -> Effect {
        Effect::Move(MoveId::new(self.id()).expect("every side condition is a move's"))
    }
}

/// Tailwind's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tailwind {}

impl ConditionState for Tailwind {
    type Kind = SideCondition;

    fn of(condition: &SideCondition) -> Option<&Self> {
        match condition {
            SideCondition::Tailwind(state) => Some(state),
            _ => None,
        }
    }
}

/// Light Screen's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LightScreen {}

impl ConditionState for LightScreen {
    type Kind = SideCondition;

    fn of(condition: &SideCondition) -> Option<&Self> {
        match condition {
            SideCondition::LightScreen(state) => Some(state),
            _ => None,
        }
    }
}

/// Reflect's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reflect {}

impl ConditionState for Reflect {
    type Kind = SideCondition;

    fn of(condition: &SideCondition) -> Option<&Self> {
        match condition {
            SideCondition::Reflect(state) => Some(state),
            _ => None,
        }
    }
}

/// Safeguard's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Safeguard {}

impl ConditionState for Safeguard {
    type Kind = SideCondition;

    fn of(condition: &SideCondition) -> Option<&Self> {
        match condition {
            SideCondition::Safeguard(state) => Some(state),
            _ => None,
        }
    }
}
