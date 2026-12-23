//! Conditions on one side of the field, such as Tailwind.
//!
//! Showdown numbers each one's state as it starts ([`StartOrder`]), and keeps a side's in
//! the order they started, which is the order it finds their handlers in. Only the
//! conditions the engine plays are here; what each does is in its move's file.

use serde::{Deserialize, Serialize};

#[cfg(doc)]
use super::StartOrder;
use super::{ConditionHooks, ConditionKind, ConditionState};
use crate::moves::tailwind;
use crate::{Effect, MoveId};

/// A condition on a side, named by the move that makes it, with its own state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "id", rename_all = "lowercase")]
pub enum SideCondition {
    /// Tailwind, which doubles the side's Speed.
    Tailwind(Tailwind),
}

impl SideCondition {
    pub(super) const fn hooks(&self) -> &'static ConditionHooks {
        match self {
            Self::Tailwind(_) => &tailwind::CONDITION,
        }
    }
}

impl ConditionKind for SideCondition {
    fn id(&self) -> &'static str {
        match self {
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
        }
    }
}
