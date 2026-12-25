//! The items that make their holder's moves of one type a fifth stronger (×4915/4096),
//! such as Charcoal for Fire: Showdown gives each the same `onBasePower` at priority 15,
//! before Helping Hand and the terrain (`damage/base_power.rs`), so they share this file.
//!
//! A typeless move, as Struggle, has no type for any of them to boost.

use crate::TypeName;
use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::damage::Hit;
use crate::effects::{BasePower, Hooks};
use crate::trace::Bearer;

/// Each item, and the type of move it boosts.
const BOOSTERS: [(&str, TypeName); 18] = [
    ("blackbelt", TypeName::Fighting),
    ("blackglasses", TypeName::Dark),
    ("charcoal", TypeName::Fire),
    ("dragonfang", TypeName::Dragon),
    ("fairyfeather", TypeName::Fairy),
    ("hardstone", TypeName::Rock),
    ("magnet", TypeName::Electric),
    ("metalcoat", TypeName::Steel),
    ("miracleseed", TypeName::Grass),
    ("mysticwater", TypeName::Water),
    ("nevermeltice", TypeName::Ice),
    ("poisonbarb", TypeName::Poison),
    ("sharpbeak", TypeName::Flying),
    ("silkscarf", TypeName::Normal),
    ("silverpowder", TypeName::Bug),
    ("softsand", TypeName::Ground),
    ("spelltag", TypeName::Ghost),
    ("twistedspoon", TypeName::Psychic),
];

/// What an item does, or `None` if it isn't one of these.
pub(super) fn hooks(id: &str) -> Option<Hooks> {
    boosted(id).map(|_| HOOKS)
}

/// The type an item boosts, if it's one of these.
fn boosted(id: &str) -> Option<TypeName> {
    BOOSTERS
        .iter()
        .find(|(item, _)| *item == id)
        .map(|&(_, kind)| kind)
}

const HOOKS: Hooks = Hooks {
    base_power: Some(BasePower {
        priority: 15,
        run: |battle, holder, hit, _| Ok(boost(battle, holder, hit)),
    }),
    ..Hooks::NONE
};

/// The boost, if the hit is of the type its holder's item boosts.
fn boost(battle: &Battle<'_>, holder: Bearer, hit: &Hit<'_>) -> Option<Modifier> {
    let kind = holder
        .pokemon()
        .and_then(|holder| battle.state.pokemon(holder).item())
        .and_then(|item| boosted(item.as_str()));
    (kind.is_some() && hit.kind() == kind).then_some(Modifier::TYPE_BOOST)
}

#[cfg(test)]
mod tests {
    use super::BOOSTERS;

    #[test]
    fn each_is_an_item_and_boosts_a_type_no_other_does() {
        for (i, (id, kind)) in BOOSTERS.iter().enumerate() {
            assert!(crate::ItemId::new(id).is_some(), "{id} isn't an item");
            assert!(BOOSTERS[..i].iter().all(|(_, other)| other != kind), "{id}");
        }
    }
}
