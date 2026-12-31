//! Conditions on the whole field: the weather, the terrain, and others such as Trick
//! Room, which Showdown calls pseudo-weather.
//!
//! Showdown keeps these in three places: one weather, one terrain, and any number of
//! pseudo-weathers. So there are three enums, and [`Field`] holds one of each of the
//! first two and a list of the third. Only Magic Room has state of its own beyond how
//! long it has left: the Pokémon that started it, which its lines name. Showdown never
//! numbers their states (their [`StartOrder`](crate::conditions::StartOrder) is 0),
//! because it makes them without a target.
//!
//! Only the conditions the engine plays are here. What they do is in `weather.rs`,
//! `terrain.rs` and the files of the moves that make them, such as `moves/trickroom.rs`.

use serde::{Deserialize, Serialize};

use super::ConditionHooks;
use super::ConditionKind;
use super::ConditionResidual;
use super::Conditions;
use super::EffectState;
use super::terrain;
use super::weather;
use crate::effects::Hooks;
use crate::moves::fairylock;
use crate::moves::gravity;
use crate::moves::magicroom;
use crate::moves::trickroom;
use crate::moves::wonderroom;
use crate::{ConditionId, Effect, MoveId, PokemonId};

/// The conditions on the whole field.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Field {
    pub(super) weather: Option<EffectState<Weather>>,
    pub(super) terrain: Option<EffectState<Terrain>>,
    pub(super) pseudo_weather: Conditions<PseudoWeather>,
}

impl Field {
    /// The weather, if any.
    #[must_use]
    pub const fn weather(&self) -> Option<&EffectState<Weather>> {
        self.weather.as_ref()
    }

    /// The terrain, if any.
    #[must_use]
    pub const fn terrain(&self) -> Option<&EffectState<Terrain>> {
        self.terrain.as_ref()
    }

    /// The other conditions on the field, such as Trick Room, in the order they started.
    #[must_use]
    pub const fn pseudo_weather(&self) -> &Conditions<PseudoWeather> {
        &self.pseudo_weather
    }

    /// Whether the weather is this one.
    #[must_use]
    pub fn weather_is(&self, weather: Weather) -> bool {
        self.weather
            .as_ref()
            .is_some_and(|now| now.condition == weather)
    }

    /// Whether the terrain is this one.
    #[must_use]
    pub fn terrain_is(&self, terrain: Terrain) -> bool {
        self.terrain
            .as_ref()
            .is_some_and(|now| now.condition == terrain)
    }

    /// Whether a pseudo-weather, such as Trick Room, is there.
    #[must_use]
    pub fn has(&self, pseudo_weather: PseudoWeather) -> bool {
        self.pseudo_weather.contains(pseudo_weather.id())
    }
}

/// The weather.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "id", rename_all = "lowercase")]
#[non_exhaustive]
pub enum Weather {
    /// Rain.
    RainDance,
    /// Harsh sunlight.
    SunnyDay,
    /// A sandstorm.
    Sandstorm,
    /// Snow.
    Snowscape,
}

impl Weather {
    /// Showdown's id for it, which is a condition's.
    pub(crate) fn condition(self) -> ConditionId {
        ConditionId::new(self.id()).expect("every weather is a condition")
    }

    #[expect(
        clippy::unused_self,
        reason = "every weather's, asked of each as of other kinds"
    )]
    pub(super) const fn hooks(self) -> &'static ConditionHooks {
        &weather::HOOKS
    }

    /// What it does at the moments the event runner runs (`event_runner.rs`): the sun
    /// keeps a Pokémon from being frozen (`weather.rs`). Its changes to damage and to a
    /// defending stat are worked out in the damage calculation (`damage.rs`,
    /// `damage/stats.rs`), as Showdown applies them straight away rather than chaining
    /// them with other effects'.
    pub(crate) const fn events(self) -> &'static Hooks {
        match self {
            Self::SunnyDay => &weather::SUN_EVENTS,
            Self::RainDance | Self::Sandstorm | Self::Snowscape => &Hooks::NONE,
        }
    }
}

impl ConditionKind for Weather {
    fn id(&self) -> &'static str {
        match self {
            Self::RainDance => "raindance",
            Self::SunnyDay => "sunnyday",
            Self::Sandstorm => "sandstorm",
            Self::Snowscape => "snowscape",
        }
    }

    fn effect(&self) -> Effect {
        Effect::Condition(self.condition())
    }
}

/// The terrain, named by the move that makes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "id", rename_all = "lowercase")]
#[non_exhaustive]
pub enum Terrain {
    /// Electric Terrain.
    ElectricTerrain,
    /// Grassy Terrain.
    GrassyTerrain,
    /// Misty Terrain.
    MistyTerrain,
    /// Psychic Terrain.
    PsychicTerrain,
}

impl Terrain {
    /// The move that makes it.
    pub(crate) fn move_id(self) -> MoveId {
        MoveId::new(self.id()).expect("every terrain is a move")
    }

    #[expect(
        clippy::unused_self,
        reason = "every terrain's, asked of each as of other kinds"
    )]
    pub(super) const fn hooks(self) -> &'static ConditionHooks {
        &terrain::HOOKS
    }

    /// What it does at the moments the event runner runs (`event_runner.rs`).
    pub(crate) const fn events(self) -> &'static Hooks {
        match self {
            Self::ElectricTerrain => &terrain::ELECTRIC_EVENTS,
            Self::MistyTerrain => &terrain::MISTY_EVENTS,
            Self::GrassyTerrain => &terrain::EVENTS,
            Self::PsychicTerrain => &terrain::PSYCHIC_EVENTS,
        }
    }
}

impl ConditionKind for Terrain {
    fn id(&self) -> &'static str {
        match self {
            Self::ElectricTerrain => "electricterrain",
            Self::GrassyTerrain => "grassyterrain",
            Self::MistyTerrain => "mistyterrain",
            Self::PsychicTerrain => "psychicterrain",
        }
    }

    fn effect(&self) -> Effect {
        Effect::Move(self.move_id())
    }
}

/// A condition on the whole field other than weather and terrain, named by the move that
/// makes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "id", rename_all = "lowercase")]
#[non_exhaustive]
pub enum PseudoWeather {
    /// Fairy Lock, which stops every Pokémon switching out.
    FairyLock,
    /// Gravity.
    Gravity,
    /// Magic Room, which makes every Pokémon's item do nothing.
    MagicRoom(MagicRoom),
    /// Trick Room.
    TrickRoom,
    /// Wonder Room.
    WonderRoom,
}

impl PseudoWeather {
    /// What it does at the moments the event runner runs (`event_runner.rs`): Gravity
    /// disables moves and Fairy Lock traps as the turn starts, and Wonder Room hints at a move's changed stat
    /// just before its `move` line. Gravity's change to accuracy is worked out where
    /// accuracy is (`accuracy.rs`).
    pub(crate) const fn events(self) -> &'static Hooks {
        match self {
            Self::FairyLock => &fairylock::EVENTS,
            Self::Gravity => &gravity::EVENTS,
            Self::WonderRoom => &wonderroom::EVENTS,
            Self::MagicRoom(_) | Self::TrickRoom => &Hooks::NONE,
        }
    }

    pub(super) const fn hooks(self) -> &'static ConditionHooks {
        match self {
            Self::FairyLock => &fairylock::CONDITION,
            Self::Gravity => &gravity::CONDITION,
            Self::MagicRoom(_) => &magicroom::CONDITION,
            Self::TrickRoom => &trickroom::CONDITION,
            Self::WonderRoom => &wonderroom::CONDITION,
        }
    }
}

impl ConditionKind for PseudoWeather {
    fn id(&self) -> &'static str {
        match self {
            Self::FairyLock => "fairylock",
            Self::Gravity => "gravity",
            Self::MagicRoom(_) => "magicroom",
            Self::TrickRoom => "trickroom",
            Self::WonderRoom => "wonderroom",
        }
    }

    fn effect(&self) -> Effect {
        Effect::Move(MoveId::new(self.id()).expect("every pseudo-weather is a move"))
    }
}

/// Magic Room's state: the Pokémon whose move started it, Showdown's `source`, which its
/// lines name as it starts and ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[non_exhaustive]
pub struct MagicRoom {
    /// The Pokémon whose move started it.
    pub source: PokemonId,
}

/// When a condition on the field acts at the end of the turn: Showdown's
/// `onFieldResidualOrder` and sub-order, with nothing else to do but count down.
pub(crate) const fn counts_down(order: u8, sub_order: u8) -> ConditionResidual {
    ConditionResidual {
        order: Some(order),
        sub_order,
        run: None,
        unported: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_showdowns_and_exist() {
        for weather in [
            Weather::RainDance,
            Weather::SunnyDay,
            Weather::Sandstorm,
            Weather::Snowscape,
        ] {
            let json = serde_json::to_value(weather).unwrap();
            assert_eq!(json["id"], weather.id());
            let _ = weather.condition();
        }
        for terrain in [
            Terrain::ElectricTerrain,
            Terrain::GrassyTerrain,
            Terrain::MistyTerrain,
            Terrain::PsychicTerrain,
        ] {
            let json = serde_json::to_value(terrain).unwrap();
            assert_eq!(json["id"], terrain.id());
            let _ = terrain.move_id();
        }
        for pseudo_weather in [
            PseudoWeather::FairyLock,
            PseudoWeather::Gravity,
            PseudoWeather::MagicRoom(MagicRoom {
                source: PokemonId {
                    side: crate::SideId::P1,
                    index: 0,
                },
            }),
            PseudoWeather::TrickRoom,
            PseudoWeather::WonderRoom,
        ] {
            let json = serde_json::to_value(pseudo_weather).unwrap();
            assert_eq!(json["id"], pseudo_weather.id());
            pseudo_weather.effect();
        }
    }
}
