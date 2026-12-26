//! How well a type of move does against a Pokémon's types: Showdown's
//! `getEffectiveness` and `getImmunity`, from ps-data's type chart.
//!
//! Effectiveness is counted in steps, as Showdown does: each of the Pokémon's types
//! that is weak to the move adds one, and each that resists it takes one away, so 2
//! means four times the damage. A type that's immune makes the whole Pokémon immune,
//! which is checked separately, before damage.
//!
//! Showdown's type chart also lists types immune to a status condition, and Dark's
//! immunity to moves made faster by Prankster. ps-data's chart has only the attacking
//! types, so those are written here, from Showdown's `data/typechart.ts`.

use ps_data::{DamageTaken, Patch, StatusId, TypeName};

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

/// Whether any of these types can't have a status condition, as Showdown's
/// `getImmunity` for a status: Electric types can't be paralyzed, Fire types burned, Ice
/// types frozen, and Poison and Steel types poisoned.
pub(crate) fn immune_to_status(status: StatusId, types: &[TypeName]) -> bool {
    let immune: &[TypeName] = match status {
        StatusId::Par => &[TypeName::Electric],
        StatusId::Brn => &[TypeName::Fire],
        StatusId::Frz => &[TypeName::Ice],
        StatusId::Psn | StatusId::Tox => &[TypeName::Poison, TypeName::Steel],
        StatusId::Slp => &[],
    };
    types.iter().any(|kind| immune.contains(kind))
}

/// Every type, in the order of Showdown's type chart, which is how its `dex.types.names()`
/// lists them, Stellar included.
pub(crate) const ALL: [TypeName; 19] = [
    TypeName::Bug,
    TypeName::Dark,
    TypeName::Dragon,
    TypeName::Electric,
    TypeName::Fairy,
    TypeName::Fighting,
    TypeName::Fire,
    TypeName::Flying,
    TypeName::Ghost,
    TypeName::Grass,
    TypeName::Ground,
    TypeName::Ice,
    TypeName::Normal,
    TypeName::Poison,
    TypeName::Psychic,
    TypeName::Rock,
    TypeName::Steel,
    TypeName::Stellar,
    TypeName::Water,
];

/// Whether a type resists a move of another, or is immune to it: its `damageTaken` for
/// it is 2 or 3.
pub(crate) fn resists(patch: &Patch, attacking: TypeName, defending: TypeName) -> bool {
    matches!(
        taken(patch, attacking, defending),
        DamageTaken::Resists | DamageTaken::Immune
    )
}

/// Whether any of these types is immune to a move made faster by Prankster: Dark is.
pub(crate) fn immune_to_prankster(types: &[TypeName]) -> bool {
    types.contains(&TypeName::Dark)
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

    #[test]
    fn status_immunities_go_by_any_type() {
        let rotom = [TypeName::Electric, TypeName::Ghost];
        assert!(immune_to_status(StatusId::Par, &rotom));
        assert!(!immune_to_status(StatusId::Brn, &rotom));
        assert!(immune_to_status(
            StatusId::Tox,
            &[TypeName::Water, TypeName::Steel]
        ));
        assert!(immune_to_prankster(&[TypeName::Fairy, TypeName::Dark]));
    }
}
