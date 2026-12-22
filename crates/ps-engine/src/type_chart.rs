//! How well a type of move does against a Pokémon's types: Showdown's
//! `getEffectiveness` and `getImmunity`, from ps-data's type chart.
//!
//! Effectiveness is counted in steps, as Showdown does: each of the Pokémon's types
//! that is weak to the move adds one, and each that resists it takes one away, so 2
//! means four times the damage. A type that's immune makes the whole Pokémon immune,
//! which is checked separately, before damage.

use ps_data::{DamageTaken, Patch, TypeName};

/// How many steps more or less effective a move of this type is against these types.
pub(crate) fn effectiveness(patch: &Patch, attacking: TypeName, types: &[TypeName]) -> i8 {
    types
        .iter()
        .map(|&defending| match taken(patch, attacking, defending) {
            DamageTaken::Weak => 1,
            DamageTaken::Resists => -1,
            DamageTaken::Neutral | DamageTaken::Immune => 0,
        })
        .sum()
}

/// Whether any of these types is immune to a move of this type.
pub(crate) fn immune(patch: &Patch, attacking: TypeName, types: &[TypeName]) -> bool {
    types
        .iter()
        .any(|&defending| taken(patch, attacking, defending) == DamageTaken::Immune)
}

fn taken(patch: &Patch, attacking: TypeName, defending: TypeName) -> DamageTaken {
    let key = ps_data::to_id(&format!("{defending:?}"));
    patch
        .typechart
        .get(key.as_str())
        .and_then(|entry| entry.damage_taken.get(&attacking))
        .copied()
        .unwrap_or(DamageTaken::Neutral)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_add_up_and_immunities_are_found() {
        let patch = ps_data::latest();
        let ground = [TypeName::Ground, TypeName::Rock];
        assert_eq!(effectiveness(&patch, TypeName::Water, &ground), 2);
        assert_eq!(
            effectiveness(&patch, TypeName::Fire, &[TypeName::Water]),
            -1
        );
        assert_eq!(
            effectiveness(&patch, TypeName::Normal, &[TypeName::Normal]),
            0
        );
        assert!(immune(
            &patch,
            TypeName::Ground,
            &[TypeName::Fire, TypeName::Flying]
        ));
        assert!(!immune(&patch, TypeName::Water, &ground));
    }
}
