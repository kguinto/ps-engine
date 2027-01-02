//! Conditions on one position of a side, which stay there whoever is in it, such as
//! Revival Blessing's mark on its user's slot, Future Sight's attack waiting to land
//! on its target's, and Wish's and Healing Wish's healing waiting for whoever is there.
//!
//! Showdown numbers each one's state as it starts ([`StartOrder`]), and keeps a slot's in
//! the order they started. Only the conditions the engine plays are here; what each does
//! is in its move's file.

use serde::{Deserialize, Serialize};

#[cfg(doc)]
use super::StartOrder;
use super::side::SwitchIn;
use super::{ConditionHooks, ConditionKind, ConditionState};
use crate::effects::Hooks;
use crate::moves::futuresight;
use crate::moves::healingwish;
use crate::moves::revivalblessing;
use crate::moves::wish;
use crate::{ConditionId, Effect, MoveId, PokemonId, Position};

/// A condition on a slot, named by the move that makes it, with its own state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "id", rename_all = "lowercase")]
#[non_exhaustive]
pub enum SlotCondition {
    /// Revival Blessing's, on its user's slot while its player chooses whom to revive.
    RevivalBlessing(RevivalBlessing),
    /// Future Sight's attack, waiting to land on whoever is in its target's slot:
    /// Showdown's `futuremove`, a condition of its own rather than the move's.
    FutureMove(FutureMove),
    /// Wish's, healing whoever is in its user's slot at the end of the next turn.
    Wish(Wish),
    /// Healing Wish's, healing the next Pokémon to come into its user's slot that's hurt
    /// or has a status.
    HealingWish(HealingWish),
}

impl SlotCondition {
    /// What it does at the moments the event runner runs (`event_runner.rs`): nothing yet, as
    /// no ported one answers any of them.
    pub(crate) const fn events(&self) -> &'static Hooks {
        match self {
            Self::RevivalBlessing(_)
            | Self::FutureMove(_)
            | Self::Wish(_)
            | Self::HealingWish(_) => &Hooks::NONE,
        }
    }

    pub(super) const fn hooks(&self) -> &'static ConditionHooks {
        match self {
            Self::RevivalBlessing(_) => &revivalblessing::CONDITION,
            Self::FutureMove(_) => &futuresight::CONDITION,
            Self::Wish(_) => &wish::CONDITION,
            Self::HealingWish(_) => &healingwish::CONDITION,
        }
    }

    /// What it does to a Pokémon coming into its slot, if anything: Showdown's
    /// `onSwitchIn` (`switch_in.rs`).
    pub(crate) const fn switch_in(&self) -> Option<SwitchIn> {
        match self {
            Self::HealingWish(_) => Some(healingwish::switch_in),
            Self::RevivalBlessing(_) | Self::FutureMove(_) | Self::Wish(_) => None,
        }
    }

    /// Whether what it does to a Pokémon coming into its slot still runs when that
    /// Pokémon's turn comes. Showdown gathers and sorts it either way, but skips one whose
    /// state no longer names the side as its holder, as Healing Wish's after a swap
    /// ([`HealingWish::swapped`]).
    pub(crate) const fn acts_on_switch_in(&self) -> bool {
        match self {
            Self::HealingWish(state) => state.acts_on_switch_in(),
            Self::RevivalBlessing(_) | Self::FutureMove(_) | Self::Wish(_) => true,
        }
    }
}

impl ConditionKind for SlotCondition {
    fn id(&self) -> &'static str {
        match self {
            Self::RevivalBlessing(_) => "revivalblessing",
            Self::FutureMove(_) => "futuremove",
            Self::Wish(_) => "wish",
            Self::HealingWish(_) => "healingwish",
        }
    }

    fn effect(&self) -> Effect {
        match self {
            Self::FutureMove(_) => {
                Effect::Condition(ConditionId::new(self.id()).expect("a condition"))
            }
            Self::RevivalBlessing(_) | Self::Wish(_) | Self::HealingWish(_) => {
                Effect::Move(MoveId::new(self.id()).expect("a move's condition"))
            }
        }
    }
}

/// Revival Blessing's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct RevivalBlessing {}

impl ConditionState for RevivalBlessing {
    type Kind = SlotCondition;

    fn of(condition: &SlotCondition) -> Option<&Self> {
        match condition {
            SlotCondition::RevivalBlessing(state) => Some(state),
            _ => None,
        }
    }
}

/// Future Sight's state: who used it, from where, and when it lands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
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
            _ => None,
        }
    }
}

/// Wish's state: who used it, how much it heals, and when.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Wish {
    /// Who used it, whom its line names: Showdown's `source`.
    pub source: PokemonId,
    /// Half its user's maximum HP, rounded down: Showdown's `hp`, which its `heal` rounds.
    pub hp: u16,
    /// Showdown's turn count when it was used, from 0 and wrapping at 256: its
    /// `startingTurn`. It heals once the count has passed this, so one used when the
    /// count is 255 never does.
    pub starting_turn: u16,
}

impl ConditionState for Wish {
    type Kind = SlotCondition;

    fn of(condition: &SlotCondition) -> Option<&Self> {
        match condition {
            SlotCondition::Wish(state) => Some(state),
            _ => None,
        }
    }
}

/// Healing Wish's state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct HealingWish {
    /// Whether Ally Switch has moved a Pokémon into its slot without its healing being
    /// used up. Showdown's `Swap` event then leaves the state naming that Pokémon as its
    /// holder, so it no longer acts on a Pokémon coming into the slot, though it stays
    /// there and still acts on one moved in by another swap (`moves/healingwish.rs`).
    /// Left out of saved state when false, so a wait no swap has touched saves as it did
    /// before the field was added.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub swapped: bool,
}

impl HealingWish {
    /// Whether it acts on a Pokémon coming into its slot: it does unless a swap has
    /// left it behind ([`swapped`](Self::swapped)).
    pub(crate) const fn acts_on_switch_in(self) -> bool {
        !self.swapped
    }
}

impl ConditionState for HealingWish {
    type Kind = SlotCondition;

    fn of(condition: &SlotCondition) -> Option<&Self> {
        match condition {
            SlotCondition::HealingWish(state) => Some(state),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conditions::{Conditions, EffectState, StartOrder};

    #[test]
    fn healing_wish_saved_before_swaps_were_tracked_is_saved_the_same() {
        // State saved before `swapped` was added has no such field: it loads as a wait no
        // swap has touched, and saves again byte for byte.
        let old = r#"[{"id":"healingwish","order":4}]"#;
        let loaded: Conditions<SlotCondition> = serde_json::from_str(old).unwrap();
        let state = loaded.find("healingwish").unwrap();
        assert_eq!(
            state.condition(),
            &SlotCondition::HealingWish(HealingWish { swapped: false })
        );
        assert!(state.condition().acts_on_switch_in());
        assert_eq!(serde_json::to_string(&loaded).unwrap(), old);
    }

    #[test]
    fn healing_wish_left_by_a_swap_is_saved_and_no_longer_acts_on_switch_in() {
        let mut slot = Conditions::<SlotCondition>::default();
        slot.push(EffectState {
            condition: SlotCondition::HealingWish(HealingWish { swapped: true }),
            duration: None,
            order: StartOrder(4),
        });
        let json = serde_json::to_string(&slot).unwrap();
        assert_eq!(json, r#"[{"id":"healingwish","swapped":true,"order":4}]"#);
        let loaded: Conditions<SlotCondition> = serde_json::from_str(&json).unwrap();
        assert_eq!(loaded, slot);
        let state = loaded.find("healingwish").unwrap();
        assert!(!state.condition().acts_on_switch_in());
    }
}
