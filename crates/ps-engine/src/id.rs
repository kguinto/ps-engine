//! Ids for the things in a battle, in Showdown's short form: `closecombat`.
//!
//! An id can only be made for something that exists in some game patch, so one
//! that's been built is never a typo. Whether it exists in the battle's own patch
//! is checked by [`BattleState::new`](crate::BattleState::new).

use std::collections::BTreeMap;
use std::fmt;
use std::sync::OnceLock;

use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

use crate::StatusId;

macro_rules! id {
    ($(#[$meta:meta])* $name:ident, $what:literal, $lookup:expr) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(&'static str);

        impl $name {
            #[doc = concat!("The id, or `None` if there's no such ", $what, " in any patch.")]
            #[must_use]
            pub fn new(id: &str) -> Option<Self> {
                let lookup: fn(&str) -> Option<&'static str> = $lookup;
                lookup(id).map(Self)
            }

            /// The id as text.
            #[must_use]
            pub const fn as_str(self) -> &'static str {
                self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(self.0)
            }
        }

        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(self.0)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let id = String::deserialize(deserializer)?;
                Self::new(&id).ok_or_else(|| {
                    de::Error::custom(format!(concat!("no such ", $what, ": {:?}"), id))
                })
            }
        }
    };
}

fn key<T>(table: &'static BTreeMap<String, T>, id: &str) -> Option<&'static str> {
    table.get_key_value(id).map(|(key, _)| key.as_str())
}

id!(
    /// A species or forme: `garchomp`, `rotomwash`, `vivillonpolar`.
    SpeciesId,
    "species",
    |id| key(&ps_data::data().pokedex, id).or_else(|| key(cosmetic_formes(), id))
);
id!(
    /// A move.
    MoveId,
    "move",
    |id| key(&ps_data::data().moves, id)
);
id!(
    /// An ability.
    AbilityId,
    "ability",
    |id| key(&ps_data::data().abilities, id)
);
id!(
    /// An item.
    ItemId,
    "item",
    |id| key(&ps_data::data().items, id)
);
id!(
    /// A nature.
    NatureId,
    "nature",
    |id| key(&ps_data::data().natures, id)
);
id!(
    /// A VGC regulation, by name: `M-D`.
    RegulationId,
    "regulation",
    |id| key(&ps_data::data().regulations, id)
);
id!(
    /// A condition shared by several moves, abilities or items, such as `par` or
    /// `confusion`. One that a single move creates, such as Substitute's, goes by
    /// the move's id.
    ConditionId,
    "condition",
    |id| CONDITIONS.iter().copied().find(|c| *c == id)
);
id!(
    /// The id of a move, ability, item or condition, without saying which. Some are
    /// shared: `confusion` is both a move and a condition.
    EffectName,
    "move, ability, item or condition",
    |id| {
        let data = ps_data::data();
        key(&data.moves, id)
            .or_else(|| key(&data.abilities, id))
            .or_else(|| key(&data.items, id))
            .or_else(|| ConditionId::new(id).map(ConditionId::as_str))
    }
);

/// Showdown's shared conditions that can come up in Champions, and `recoil`, `drain`,
/// `steelbeam` and the ids of moves that crash, such as `highjumpkick`, which Showdown
/// names as the causes of recoil damage, of a draining move's healing, of what Steel
/// Beam costs its user and of crash damage (`moves/highjumpkick.rs`). None is a
/// condition Showdown has. `healblock` is the move
/// Heal Block's condition, and Heal Block isn't in Champions, but Psychic Noise starts
/// it, so a recording can name it in a tie.
const CONDITIONS: &[&str] = &[
    "axekick",
    "brn",
    "choicelock",
    "commanded",
    "commanding",
    "confusion",
    "drain",
    "flinch",
    "frz",
    "futuremove",
    "gem",
    "healblock",
    "healreplacement",
    "highjumpkick",
    "lockedmove",
    "mustrecharge",
    "par",
    "partiallytrapped",
    "psn",
    "raindance",
    "recoil",
    "sandstorm",
    "slp",
    "snowscape",
    "stall",
    "steelbeam",
    "sunnyday",
    "supercellslam",
    "tox",
    "trapped",
    "trapper",
    "twoturnmove",
];

/// Something that can cause things to happen in a battle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Effect {
    /// A move, or the condition it creates.
    Move(MoveId),
    /// An ability.
    Ability(AbilityId),
    /// An item.
    Item(ItemId),
    /// A shared condition.
    Condition(ConditionId),
}

impl Effect {
    /// The id without its kind.
    #[must_use]
    pub const fn name(self) -> EffectName {
        EffectName(match self {
            Self::Move(id) => id.as_str(),
            Self::Ability(id) => id.as_str(),
            Self::Item(id) => id.as_str(),
            Self::Condition(id) => id.as_str(),
        })
    }
}

/// The condition behind a status, which Showdown writes as the status's id: `par`.
pub(crate) fn status_condition(status: StatusId) -> ConditionId {
    let id = match status {
        StatusId::Brn => "brn",
        StatusId::Frz => "frz",
        StatusId::Par => "par",
        StatusId::Psn => "psn",
        StatusId::Slp => "slp",
        StatusId::Tox => "tox",
    };
    ConditionId::new(id).expect("every status is a condition")
}

/// Formes that only look different, such as `vivillonpolar`, and the id of the
/// species that has their data. ps-data lists them by name under that species.
fn cosmetic_formes() -> &'static BTreeMap<String, &'static str> {
    static FORMES: OnceLock<BTreeMap<String, &'static str>> = OnceLock::new();
    FORMES.get_or_init(|| {
        ps_data::data()
            .pokedex
            .iter()
            .flat_map(|(id, versions)| {
                versions
                    .iter()
                    .flat_map(|v| v.data.cosmetic_formes.iter().flatten())
                    .map(|name| (ps_data::to_id(name), id.as_str()))
            })
            .collect()
    })
}

impl SpeciesId {
    /// The id of the species that holds this one's data: itself, unless it's a
    /// forme that only looks different.
    pub(crate) fn data_id(self) -> &'static str {
        if ps_data::data().pokedex.contains_key(self.0) {
            self.0
        } else {
            cosmetic_formes()[self.0]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_real_ids_can_be_made() {
        assert_eq!(MoveId::new("closecombat").unwrap().as_str(), "closecombat");
        assert_eq!(MoveId::new("Close Combat"), None);
        assert_eq!(ItemId::new("closecombat"), None);
        assert_eq!(ConditionId::new("substitute"), None);
    }

    #[test]
    fn an_effect_name_can_be_any_kind() {
        for id in ["bulletseed", "static", "quickclaw", "par"] {
            assert_eq!(EffectName::new(id).unwrap().as_str(), id);
        }
        assert_eq!(EffectName::new("nothing"), None);
    }

    #[test]
    fn cosmetic_formes_use_their_species_data() {
        let polar = SpeciesId::new("vivillonpolar").unwrap();
        assert_eq!(polar.as_str(), "vivillonpolar");
        assert_eq!(polar.data_id(), "vivillon");
        // This one has an entry of its own.
        let fancy = SpeciesId::new("vivillonfancy").unwrap();
        assert_eq!(fancy.data_id(), "vivillonfancy");
    }

    #[test]
    fn ids_are_saved_as_text() {
        let id = AbilityId::new("intimidate").unwrap();
        assert_eq!(serde_json::to_string(&id).unwrap(), "\"intimidate\"");
        assert_eq!(
            serde_json::from_str::<AbilityId>("\"intimidate\"").unwrap(),
            id
        );
        assert!(serde_json::from_str::<AbilityId>("\"intimidated\"").is_err());
    }
}
