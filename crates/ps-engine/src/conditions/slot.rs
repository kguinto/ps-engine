//! Conditions on one position of a side, which stay there whoever is in it, such as
//! Revival Blessing's mark on its user's slot.
//!
//! Showdown numbers each one's state as it starts ([`StartOrder`]), and keeps a slot's in
//! the order they started. Only the conditions the engine plays are here; what each does
//! is in its move's file.

use serde::{Deserialize, Serialize};

#[cfg(doc)]
use super::StartOrder;
use super::{ConditionHooks, ConditionKind, ConditionState};
use crate::moves::revivalblessing;
use crate::{Effect, MoveId};

/// A condition on a slot, named by the move that makes it, with its own state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "id", rename_all = "lowercase")]
pub enum SlotCondition {
    /// Revival Blessing's, on its user's slot while its player chooses whom to revive.
    RevivalBlessing(RevivalBlessing),
}

impl SlotCondition {
    pub(super) const fn hooks(&self) -> &'static ConditionHooks {
        match self {
            Self::RevivalBlessing(_) => &revivalblessing::CONDITION,
        }
    }
}

impl ConditionKind for SlotCondition {
    fn id(&self) -> &'static str {
        match self {
            Self::RevivalBlessing(_) => "revivalblessing",
        }
    }

    fn effect(&self) -> Effect {
        Effect::Move(MoveId::new(self.id()).expect("every slot condition is a move's"))
    }
}

/// Revival Blessing's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RevivalBlessing {}

impl ConditionState for RevivalBlessing {
    type Kind = SlotCondition;

    fn of(condition: &SlotCondition) -> Option<&Self> {
        match condition {
            SlotCondition::RevivalBlessing(state) => Some(state),
        }
    }
}
