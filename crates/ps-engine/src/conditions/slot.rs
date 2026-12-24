//! Conditions on one position of a side, which stay there whoever is in it, such as
//! Revival Blessing's mark on its user's slot, and Future Sight's attack waiting to land
//! on its target's.
//!
//! Showdown numbers each one's state as it starts ([`StartOrder`]), and keeps a slot's in
//! the order they started. Only the conditions the engine plays are here; what each does
//! is in its move's file.

use serde::{Deserialize, Serialize};

#[cfg(doc)]
use super::StartOrder;
use super::{ConditionHooks, ConditionKind, ConditionState};
use crate::effects::Hooks;
use crate::moves::futuresight;
use crate::moves::revivalblessing;
use crate::{ConditionId, Effect, MoveId, PokemonId, Position};

/// A condition on a slot, named by the move that makes it, with its own state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "id", rename_all = "lowercase")]
pub enum SlotCondition {
    /// Revival Blessing's, on its user's slot while its player chooses whom to revive.
    RevivalBlessing(RevivalBlessing),
    /// Future Sight's attack, waiting to land on whoever is in its target's slot:
    /// Showdown's `futuremove`, a condition of its own rather than the move's.
    FutureMove(FutureMove),
}

impl SlotCondition {
    /// What it does at the moments the event runner runs (`event_runner.rs`): nothing yet, as
    /// neither ported one answers any of them.
    pub(crate) const fn events(&self) -> &'static Hooks {
        match self {
            Self::RevivalBlessing(_) | Self::FutureMove(_) => &Hooks::NONE,
        }
    }

    pub(super) const fn hooks(&self) -> &'static ConditionHooks {
        match self {
            Self::RevivalBlessing(_) => &revivalblessing::CONDITION,
            Self::FutureMove(_) => &futuresight::CONDITION,
        }
    }
}

impl ConditionKind for SlotCondition {
    fn id(&self) -> &'static str {
        match self {
            Self::RevivalBlessing(_) => "revivalblessing",
            Self::FutureMove(_) => "futuremove",
        }
    }

    fn effect(&self) -> Effect {
        match self {
            Self::FutureMove(_) => {
                Effect::Condition(ConditionId::new(self.id()).expect("a condition"))
            }
            Self::RevivalBlessing(_) => {
                Effect::Move(MoveId::new(self.id()).expect("a move's condition"))
            }
        }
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
            SlotCondition::FutureMove(_) => None,
        }
    }
}

/// Future Sight's state: who used it, from where, and when it lands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FutureMove {
    /// Who used it, whose stats the hit uses, even if it has left the field.
    pub source: PokemonId,
    /// Where its user was when it used it, which names the hit's rolls: Showdown's
    /// `sourceSlot`.
    pub source_slot: Position,
    /// The turn count at whose end it lands, which Showdown counts from 0 and wraps at
    /// 256: its `endingTurn`. One of 256 or more never lands.
    pub ending_turn: u16,
}

impl ConditionState for FutureMove {
    type Kind = SlotCondition;

    fn of(condition: &SlotCondition) -> Option<&Self> {
        match condition {
            SlotCondition::FutureMove(state) => Some(state),
            SlotCondition::RevivalBlessing(_) => None,
        }
    }
}
