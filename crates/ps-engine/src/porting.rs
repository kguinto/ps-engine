//! How far the engine has ported each effect that Showdown has code for, so that progress
//! can be counted.
//!
//! The effects are those in `effects-with-code.txt` (`effects_with_code.rs`). An ability or
//! an item is ported if it has a file under `effects/`, and quiet if it's in `effects.rs`'s
//! list of those with nothing to do yet. A move is ported if it has a file under `moves/`.
//! A condition is ported if one of the kinds of condition has it (`conditions/`), and so
//! is a move that isn't in Champions whose condition one of them has. Anything
//! else is unported: a battle that reaches it stops with an error naming it.
//!
//! This only reports what the engine already decides elsewhere. It decides nothing.

use serde::{Deserialize, Serialize};

use crate::effects_with_code::listed;
use crate::{AbilityId, Effect, ItemId, MoveId};

/// How far the engine has an effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Porting {
    /// The engine does what it does.
    Ported,
    /// Its code in Showdown can't do anything yet in the battles the engine can play, so
    /// the engine needs nothing for it.
    Quiet,
    /// A battle that reaches it stops, naming it.
    Unported,
}

impl Porting {
    /// The word for it, such as `quiet`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Ported => "ported",
            Self::Quiet => "quiet",
            Self::Unported => "unported",
        }
    }
}

/// Every effect that Showdown has code for, as `kind:id` such as `item:leftovers`, in
/// order, with how far the engine has it.
pub fn effects_with_code() -> impl Iterator<Item = (&'static str, Porting)> {
    listed().iter().map(|&effect| (effect, porting(effect)))
}

/// How far the engine has one effect, named `kind:id`.
fn porting(effect: &str) -> Porting {
    let (kind, id) = effect.split_once(':').unwrap_or(("", effect));
    let effect = match kind {
        "ability" => AbilityId::new(id).map(Effect::Ability),
        "item" => ItemId::new(id).map(Effect::Item),
        "move" => MoveId::new(id).map(Effect::Move),
        _ => None,
    };
    match effect {
        Some(Effect::Ability(id)) => crate::effects::ability_porting(id),
        Some(Effect::Item(id)) => crate::effects::item_porting(id),
        Some(Effect::Move(id)) if crate::moves::is_ported(id) => Porting::Ported,
        None if kind == "condition" && PORTED_CONDITIONS.contains(&id) => Porting::Ported,
        None if kind == "move" && PORTED_MOVE_CONDITIONS.contains(&id) => Porting::Ported,
        _ => Porting::Unported,
    }
}

/// The ids of moves that aren't in Champions but whose condition another effect starts
/// and one of the kinds has, as Psychic Noise starts Heal Block's
/// (`conditions/healblock.rs`): their code in Showdown is the condition's, so they're
/// ported with it. A test checks each against the kinds.
const PORTED_MOVE_CONDITIONS: &[&str] = &["healblock"];

/// The ids of every condition one of the kinds has (`conditions/`), of those that are
/// conditions in Showdown rather than a move's, sorted. A condition named after the move
/// that makes it, such as Tailwind, is counted with the move. A test checks this against
/// the kinds themselves, so a kind's new condition can't be left out.
const PORTED_CONDITIONS: &[&str] = &[
    "brn",
    "choicelock",
    "commanded",
    "commanding",
    "confusion",
    "flinch",
    "frz",
    "futuremove",
    "gem",
    "lockedmove",
    "mustrecharge",
    "par",
    "partiallytrapped",
    "psn",
    "raindance",
    "sandstorm",
    "slp",
    "snowscape",
    "stall",
    "sunnyday",
    "tox",
    "trapped",
    "twoturnmove",
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conditions::PseudoWeather;
    use crate::conditions::SideCondition;
    use crate::conditions::SlotCondition;
    use crate::conditions::Status;
    use crate::conditions::Terrain;
    use crate::conditions::Volatile;
    use crate::conditions::Weather;

    fn of(effect: &str) -> Porting {
        effects_with_code()
            .find(|(name, _)| *name == effect)
            .unwrap_or_else(|| panic!("{effect} isn't listed"))
            .1
    }

    #[test]
    fn each_kind_is_ported_quiet_or_unported() {
        assert_eq!(of("ability:drizzle"), Porting::Ported);
        assert_eq!(of("ability:levitate"), Porting::Quiet);
        assert_eq!(of("item:lifeorb"), Porting::Ported);
        assert_eq!(of("item:heatrock"), Porting::Quiet);
        assert_eq!(of("move:tailwind"), Porting::Ported);
        assert_eq!(of("move:protect"), Porting::Ported);
        assert_eq!(of("move:courtchange"), Porting::Unported);
        assert_eq!(of("condition:par"), Porting::Ported);
        assert_eq!(of("condition:brn"), Porting::Ported);
        assert_eq!(of("condition:frz"), Porting::Ported);
        assert_eq!(of("condition:lockedmove"), Porting::Ported);
        assert_eq!(of("condition:commanded"), Porting::Ported);
        assert_eq!(of("move:healblock"), Porting::Ported);
        assert_eq!(effects_with_code().count(), listed().len());
    }

    #[test]
    fn every_ported_condition_is_one_showdown_has_code_for() {
        for id in PORTED_CONDITIONS {
            assert_eq!(of(&format!("condition:{id}")), Porting::Ported, "{id}");
        }
        assert!(PORTED_CONDITIONS.is_sorted());
    }

    /// Whether one of the kinds of condition has a condition with this id. Each kind is
    /// saved under its conditions' ids, so reading back just the id fails as an unknown
    /// variant only if the kind has no such condition; any other failure is a missing
    /// field of a condition it does have.
    fn a_kind_has(id: &str) -> bool {
        fn has<K: serde::de::DeserializeOwned>(id: &str) -> bool {
            serde_json::from_value::<K>(serde_json::json!({ "id": id })).map_or_else(
                |error| !error.to_string().contains("unknown variant"),
                |_: K| true,
            )
        }
        has::<Weather>(id)
            || has::<Terrain>(id)
            || has::<PseudoWeather>(id)
            || has::<SideCondition>(id)
            || has::<SlotCondition>(id)
            || has::<Status>(id)
            || has::<Volatile>(id)
    }

    /// A move not in Champions is counted as ported only if a kind has its condition.
    #[test]
    fn every_ported_move_condition_is_one_a_kind_has() {
        for id in PORTED_MOVE_CONDITIONS {
            assert!(crate::MoveId::new(id).is_none(), "{id} is in Champions");
            assert!(a_kind_has(id), "{id}");
        }
    }

    /// The conditions Showdown has code for that one of the kinds has are exactly those
    /// counted as ported (#238: Stall was once left out).
    #[test]
    fn every_condition_a_kind_has_is_counted() {
        for id in listed()
            .iter()
            .filter_map(|effect| effect.strip_prefix("condition:"))
        {
            assert_eq!(PORTED_CONDITIONS.contains(&id), a_kind_has(id), "{id}");
        }
        assert!(a_kind_has("stall") && a_kind_has("raindance") && a_kind_has("brn"));
        assert!(a_kind_has("frz") && a_kind_has("lockedmove") && a_kind_has("commanded"));
        // Named after the moves that make them, so counted with the moves.
        let listed: Vec<_> = listed()
            .iter()
            .filter_map(|effect| effect.strip_prefix("condition:"))
            .collect();
        for id in ["tailwind", "trickroom", "helpinghand", "electricterrain"] {
            assert!(a_kind_has(id) && !listed.contains(&id), "{id}");
        }
    }
}
