//! Conditions on one side of the field, such as Tailwind.
//!
//! Showdown numbers each one's state as it starts ([`StartOrder`]), and keeps a side's in
//! the order they started, which is the order it finds their handlers in. Only the
//! conditions the engine plays are here; what each does is in its move's file.
//!
//! An entry hazard, such as Stealth Rock, acts on each Pokémon that comes onto its side
//! (`switch_in.rs`): its `onSwitchIn`, which [`SideCondition::switch_in`] gives.

use serde::{Deserialize, Serialize};

#[cfg(doc)]
use super::StartOrder;
use super::{ConditionHooks, ConditionKind, ConditionState};
use crate::battle::Battle;
use crate::effects::Hooks;
use crate::moves::auroraveil;
use crate::moves::lightscreen;
use crate::moves::quickguard;
use crate::moves::reflect;
use crate::moves::safeguard;
use crate::moves::side_guard;
use crate::moves::spikes;
use crate::moves::stealthrock;
use crate::moves::stickyweb;
use crate::moves::tailwind;
use crate::moves::toxicspikes;
use crate::moves::wideguard;
use crate::{Effect, MoveId, PokemonId, StepError};

/// What an entry hazard does to a Pokémon coming onto its side.
pub(crate) type SwitchIn = fn(&mut Battle<'_>, PokemonId) -> Result<(), StepError>;

/// A condition on a side, named by the move that makes it, with its own state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "id", rename_all = "lowercase")]
#[non_exhaustive]
pub enum SideCondition {
    /// Aurora Veil, which weakens physical and special attacks on the side.
    AuroraVeil(AuroraVeil),
    /// Light Screen, which weakens special attacks on the side.
    LightScreen(LightScreen),
    /// Quick Guard, which keeps moves with raised priority from the side this turn.
    QuickGuard(QuickGuard),
    /// Reflect, which weakens physical attacks on the side.
    Reflect(Reflect),
    /// Safeguard, which keeps foes from giving the side a status.
    Safeguard(Safeguard),
    /// Spikes, which hurt each Pokémon on the ground that comes onto the side.
    Spikes(Spikes),
    /// Stealth Rock, which hurts each Pokémon that comes onto the side.
    StealthRock(StealthRock),
    /// Sticky Web, which lowers the Speed of each Pokémon on the ground that comes onto
    /// the side.
    StickyWeb(StickyWeb),
    /// Tailwind, which doubles the side's Speed.
    Tailwind(Tailwind),
    /// Toxic Spikes, which poison each Pokémon on the ground that comes onto the side.
    ToxicSpikes(ToxicSpikes),
    /// Wide Guard, which keeps moves that hit more than one Pokémon from the side this
    /// turn.
    WideGuard(WideGuard),
}

impl SideCondition {
    /// What it does at the moments the event runner runs (`event_runner.rs`).
    pub(crate) const fn events(&self) -> &'static Hooks {
        match self {
            Self::AuroraVeil(_) => &auroraveil::EVENTS,
            Self::LightScreen(_) => &lightscreen::EVENTS,
            Self::Reflect(_) => &reflect::EVENTS,
            Self::QuickGuard(_) => &quickguard::EVENTS,
            Self::Tailwind(_) => &tailwind::EVENTS,
            Self::WideGuard(_) => &wideguard::EVENTS,
            Self::Safeguard(_) => &safeguard::EVENTS,
            Self::Spikes(_) | Self::StealthRock(_) | Self::StickyWeb(_) | Self::ToxicSpikes(_) => {
                &Hooks::NONE
            }
        }
    }

    pub(super) const fn hooks(&self) -> &'static ConditionHooks {
        match self {
            Self::AuroraVeil(_) => &auroraveil::CONDITION,
            Self::LightScreen(_) => &lightscreen::CONDITION,
            Self::Reflect(_) => &reflect::CONDITION,
            Self::Safeguard(_) => &safeguard::CONDITION,
            Self::Spikes(_) => &spikes::CONDITION,
            Self::StealthRock(_) => &stealthrock::CONDITION,
            Self::StickyWeb(_) => &stickyweb::CONDITION,
            Self::Tailwind(_) => &tailwind::CONDITION,
            Self::ToxicSpikes(_) => &toxicspikes::CONDITION,
            Self::QuickGuard(_) | Self::WideGuard(_) => &side_guard::CONDITION,
        }
    }

    /// What it does to a Pokémon coming onto its side, if it's an entry hazard.
    pub(crate) const fn switch_in(&self) -> Option<SwitchIn> {
        match self {
            Self::Spikes(_) => Some(spikes::switch_in),
            Self::StealthRock(_) => Some(stealthrock::switch_in),
            Self::StickyWeb(_) => Some(stickyweb::switch_in),
            Self::ToxicSpikes(_) => Some(toxicspikes::switch_in),
            Self::AuroraVeil(_)
            | Self::LightScreen(_)
            | Self::Reflect(_)
            | Self::Safeguard(_)
            | Self::QuickGuard(_)
            | Self::Tailwind(_)
            | Self::WideGuard(_) => None,
        }
    }
}

impl ConditionKind for SideCondition {
    fn id(&self) -> &'static str {
        match self {
            Self::AuroraVeil(_) => "auroraveil",
            Self::LightScreen(_) => "lightscreen",
            Self::Reflect(_) => "reflect",
            Self::Safeguard(_) => "safeguard",
            Self::Spikes(_) => "spikes",
            Self::StealthRock(_) => "stealthrock",
            Self::StickyWeb(_) => "stickyweb",
            Self::Tailwind(_) => "tailwind",
            Self::ToxicSpikes(_) => "toxicspikes",
            Self::QuickGuard(_) => "quickguard",
            Self::WideGuard(_) => "wideguard",
        }
    }

    fn effect(&self) -> Effect {
        Effect::Move(MoveId::new(self.id()).expect("every side condition is a move's"))
    }
}

/// Tailwind's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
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

/// Aurora Veil's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct AuroraVeil {}

impl ConditionState for AuroraVeil {
    type Kind = SideCondition;

    fn of(condition: &SideCondition) -> Option<&Self> {
        match condition {
            SideCondition::AuroraVeil(state) => Some(state),
            _ => None,
        }
    }
}

/// Light Screen's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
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
#[non_exhaustive]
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
#[non_exhaustive]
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

/// Stealth Rock's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct StealthRock {}

impl ConditionState for StealthRock {
    type Kind = SideCondition;

    fn of(condition: &SideCondition) -> Option<&Self> {
        match condition {
            SideCondition::StealthRock(state) => Some(state),
            _ => None,
        }
    }
}

/// Spikes' state: how many layers there are, 1 to 3.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Spikes {
    /// How many layers there are: each hurts Pokémon coming in more.
    pub layers: u8,
}

impl ConditionState for Spikes {
    type Kind = SideCondition;

    fn of(condition: &SideCondition) -> Option<&Self> {
        match condition {
            SideCondition::Spikes(state) => Some(state),
            _ => None,
        }
    }
}

/// Sticky Web's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct StickyWeb {}

impl ConditionState for StickyWeb {
    type Kind = SideCondition;

    fn of(condition: &SideCondition) -> Option<&Self> {
        match condition {
            SideCondition::StickyWeb(state) => Some(state),
            _ => None,
        }
    }
}

/// Toxic Spikes' state: how many layers there are, 1 or 2.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ToxicSpikes {
    /// How many layers there are: 1 poisons, 2 badly poison.
    pub layers: u8,
}

impl ConditionState for ToxicSpikes {
    type Kind = SideCondition;

    fn of(condition: &SideCondition) -> Option<&Self> {
        match condition {
            SideCondition::ToxicSpikes(state) => Some(state),
            _ => None,
        }
    }
}

/// Quick Guard's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct QuickGuard {}

impl ConditionState for QuickGuard {
    type Kind = SideCondition;

    fn of(condition: &SideCondition) -> Option<&Self> {
        match condition {
            SideCondition::QuickGuard(state) => Some(state),
            _ => None,
        }
    }
}

/// Wide Guard's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct WideGuard {}

impl ConditionState for WideGuard {
    type Kind = SideCondition;

    fn of(condition: &SideCondition) -> Option<&Self> {
        match condition {
            SideCondition::WideGuard(state) => Some(state),
            _ => None,
        }
    }
}
