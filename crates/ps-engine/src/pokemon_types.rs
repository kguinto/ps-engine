//! A Pokémon's types as effects change them in battle: what they changed
//! ([`TypeChange`]), kept on the Pokémon beside the types its forme gives, and the types
//! the rest of the engine reads from the two.
//!
//! Showdown keeps a Pokémon's types (`types`) and a type added on top (`addedType`). Its
//! forme sets the first and clears the second (`setSpecies`), so changing forme or
//! leaving the field undoes both. An effect can set the first, as Soak does (`setType`,
//! which also takes away an added type), or the second, as Forest's Curse does
//! (`addType`, which replaces any added before). The engine keeps the forme's types on
//! the Pokémon as it always has, and here only what effects changed, so a Pokémon that
//! nothing has changed is saved as before. The operations are in `set_type.rs`.
//!
//! Burn Up and Double Shock leave `???` in place of the type they take away
//! ([`PokemonType::Typeless`]). It's listed as a type, in the log and wherever Showdown
//! compares a Pokémon's list of types, as Soak does, and it keeps the list from being
//! empty, which would make the Pokémon Normal. But no move is strong or weak against
//! it, so the types every check reads ([`TypeChange::types`]) leave it out.
//!
//! Showdown also keeps the types a Pokémon's foes were last shown (`apparentType`) and
//! whether they know its types (`knownType`), which differ from the real ones only once
//! Reflect Type copies a foe's types. As the next turn starts, the real types are shown
//! (`-start|p1a: Porygon2|typechange|Ice/Ground|[silent]`), and a Pokémon that has been
//! attacked has its types known again; one whose types aren't known may be warned of a
//! foe's trap even as a Ghost type (`trap_pokemon.rs`).
//!
//! Showdown's `getTypes` also runs a `Type` event, in which only Roost's condition takes
//! a type away: Flying, for the turn (`moves/roost.rs`). The Pokémon applies it as it
//! gives its types (`Pokemon::types`, `Pokemon::listed_types`), so nothing here keeps
//! it.

use std::borrow::Cow;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::TypeName;

/// A type as an effect can set it: one of the game's, or `???`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PokemonType {
    /// `???`: none, in place of a type Burn Up or Double Shock took away.
    #[serde(rename = "???")]
    Typeless,
    /// One of the game's types.
    #[serde(untagged)]
    Typed(TypeName),
}

impl fmt::Display for PokemonType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Typeless => f.write_str("???"),
            Self::Typed(kind) => write!(f, "{kind:?}"),
        }
    }
}

/// What effects have changed of a Pokémon's types since it came in or last changed
/// forme.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct TypeChange {
    /// The types an effect set in place of its forme's: Showdown's `types`, once
    /// `setType` has changed them. `None` while they're its forme's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set: Option<Vec<PokemonType>>,
    /// The type an effect added: Showdown's `addedType`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub added: Option<TypeName>,
    /// The types its foes were last shown, while they may differ from the ones it has:
    /// Showdown's `apparentType`, which Reflect Type leaves as it was when it copies a
    /// foe's types. The next turn shows the real ones as it starts (`set_type.rs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub apparent: Option<Vec<PokemonType>>,
    /// Whether its foes don't know its types: Showdown's `knownType` set to `false`, as
    /// Reflect Type leaves it when it copies a foe's types. Any record of an attack on
    /// it, even an ally's status move (`attacked_by.rs`), makes them known as the next
    /// turn starts.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unknown: bool,
}

impl TypeChange {
    /// Whether nothing has changed.
    #[must_use]
    pub fn is_none(&self) -> bool {
        *self == Self::default()
    }

    /// The types as Showdown lists them (`getTypes`), given the forme's: those set, or
    /// the forme's, `???` included, Normal if there are none, then the type added, if
    /// asked for.
    #[must_use]
    pub fn listed(&self, forme: &[TypeName], with_added: bool) -> Vec<PokemonType> {
        self.listed_for(forme, with_added, false)
    }

    /// The types every check of a type reads, given the forme's: the listed ones with
    /// the type added, leaving out `???`. They're the forme's own while nothing has
    /// changed.
    #[must_use]
    pub fn types<'a>(&self, forme: &'a [TypeName]) -> Cow<'a, [TypeName]> {
        self.types_for(forme, false)
    }

    /// The listed types, as [`listed`](Self::listed), without Flying if the Pokémon
    /// has Roost's condition (`roosting`), which Showdown's `Type` event takes away
    /// before the type added goes on (`moves/roost.rs`).
    pub(crate) fn listed_for(
        &self,
        forme: &[TypeName],
        with_added: bool,
        roosting: bool,
    ) -> Vec<PokemonType> {
        let mut types: Vec<PokemonType> = match &self.set {
            Some(set) => set.clone(),
            None => forme.iter().copied().map(PokemonType::Typed).collect(),
        };
        if roosting {
            types = crate::moves::roost::without_flying(types);
        }
        if types.is_empty() {
            types.push(PokemonType::Typed(TypeName::Normal));
        }
        if with_added && let Some(added) = self.added {
            types.push(PokemonType::Typed(added));
        }
        types
    }

    /// The types every check reads, as [`types`](Self::types), without Flying if the
    /// Pokémon has Roost's condition (`roosting`).
    pub(crate) fn types_for<'a>(
        &self,
        forme: &'a [TypeName],
        roosting: bool,
    ) -> Cow<'a, [TypeName]> {
        if self.is_none() && !forme.is_empty() && !roosting {
            return Cow::Borrowed(forme);
        }
        Cow::Owned(
            self.listed_for(forme, true, roosting)
                .into_iter()
                .filter_map(|kind| match kind {
                    PokemonType::Typed(kind) => Some(kind),
                    PokemonType::Typeless => None,
                })
                .collect(),
        )
    }
}

/// The types as the log writes them: joined with `/`.
pub(crate) fn shown(types: &[PokemonType]) -> String {
    types
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typeless_is_saved_as_showdown_writes_it() {
        let types = vec![PokemonType::Typeless, PokemonType::Typed(TypeName::Flying)];
        let saved = serde_json::to_string(&types).unwrap();
        assert_eq!(saved, r#"["???","Flying"]"#);
        let loaded: Vec<PokemonType> = serde_json::from_str(&saved).unwrap();
        assert_eq!(loaded, types);
        assert_eq!(shown(&types), "???/Flying");
    }

    #[test]
    fn checks_leave_out_typeless_but_keep_the_added_type() {
        let change = TypeChange {
            set: Some(vec![PokemonType::Typeless]),
            added: Some(TypeName::Grass),
            ..TypeChange::default()
        };
        let forme = [TypeName::Fire];
        assert_eq!(*change.types(&forme), [TypeName::Grass]);
        assert_eq!(
            change.listed(&forme, true),
            [PokemonType::Typeless, PokemonType::Typed(TypeName::Grass)]
        );
        assert_eq!(*TypeChange::default().types(&forme), forme);
    }
}
