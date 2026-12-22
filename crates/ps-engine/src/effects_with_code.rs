//! Which effects Showdown has code for, so the engine can tell an effect it hasn't
//! ported from one with nothing to port.
//!
//! The list is `effects-with-code.txt`, next to this crate's `Cargo.toml`, built
//! into the engine so that it never reads a file. `cargo xtask parity coverage`
//! writes it from Showdown and ps-data, and CI fails if it's out of date. It has
//! every effect with a function of its own in Showdown, and the abilities and items
//! that Showdown handles elsewhere, such as Levitate in its battle engine and Light
//! Clay in the code of Reflect. A move with no function of its own isn't listed:
//! what it does is in its data.
//!
//! It isn't narrowed to what Champions can reach. A team can bring an ability that no
//! Pokémon in ps-data has, such as Dancer, and that still needs porting.

use crate::Effect;

/// The list, one effect on each line as `kind:id`, sorted, after comment lines
/// that start with `#`.
const LIST: &str = include_str!("../effects-with-code.txt");

impl Effect {
    /// Whether Showdown has code for this effect. If it does and the engine has
    /// none, the engine hasn't ported it; if it doesn't, there's nothing to port.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "the engine plays no effects yet; it will once it does"
        )
    )]
    pub(crate) fn has_code(self) -> bool {
        let (kind, id) = match self {
            Self::Move(id) => ("move", id.as_str()),
            Self::Ability(id) => ("ability", id.as_str()),
            Self::Item(id) => ("item", id.as_str()),
            Self::Condition(id) => ("condition", id.as_str()),
        };
        listed()
            .binary_search(&format!("{kind}:{id}").as_str())
            .is_ok()
    }
}

/// The list's effects, without its comments.
fn listed() -> &'static [&'static str] {
    static LISTED: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    LISTED.get_or_init(|| {
        LIST.lines()
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AbilityId, ConditionId, ItemId, MoveId};

    #[test]
    fn the_list_is_sorted_and_every_line_names_a_kind() {
        let effects = listed();
        assert!(effects.windows(2).all(|pair| pair[0] < pair[1]));
        for effect in effects {
            let (kind, id) = effect.split_once(':').unwrap();
            assert!(["ability", "condition", "item", "move"].contains(&kind));
            assert!(!id.is_empty());
        }
    }

    #[test]
    fn effects_with_functions_of_their_own_have_code() {
        assert!(Effect::Move(MoveId::new("protect").unwrap()).has_code());
        assert!(Effect::Ability(AbilityId::new("intimidate").unwrap()).has_code());
        assert!(Effect::Item(ItemId::new("leftovers").unwrap()).has_code());
        assert!(Effect::Condition(ConditionId::new("par").unwrap()).has_code());
    }

    #[test]
    fn effects_that_showdown_handles_elsewhere_have_code() {
        for ability in ["levitate", "earlybird", "battlearmor", "dancer"] {
            assert!(Effect::Ability(AbilityId::new(ability).unwrap()).has_code());
        }
        assert!(Effect::Item(ItemId::new("lightclay").unwrap()).has_code());
    }

    #[test]
    fn effects_that_do_nothing_have_no_code() {
        assert!(!Effect::Ability(AbilityId::new("honeygather").unwrap()).has_code());
        assert!(!Effect::Move(MoveId::new("aerialace").unwrap()).has_code());
    }
}
