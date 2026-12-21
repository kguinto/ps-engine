//! Each Pokémon as the battle begins, Showdown's beside the engine's: the stats, HP,
//! PP, item and ability the engine works out when it sets a battle up. The engine's
//! side and what's compared come from `starting_pokemon.rs`, as the checker's do, so a view
//! shows exactly what the checker compares.

use ps_engine::SideId;
use serde::{Deserialize, Serialize};

use crate::check;
use crate::recording::{Scenario, Snapshot};
use crate::starting_pokemon::{self, StartingPokemon};

/// Each Pokémon as the battle begins: Showdown's and the engine's.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Setup {
    /// Why the engine couldn't set the battle up, if it couldn't.
    pub engine_error: Option<String>,
    /// Each Pokémon brought to the battle, player 1's first, in team order.
    pub pokemon: Vec<PokemonSetup>,
}

impl Setup {
    /// The fields where the engine has something different.
    pub fn differences(&self) -> impl Iterator<Item = (&PokemonSetup, &SetupField)> {
        self.pokemon.iter().flat_map(|pokemon| {
            pokemon
                .fields
                .iter()
                .filter(|field| field.differs())
                .map(move |field| (pokemon, field))
        })
    }
}

/// One Pokémon as the battle begins.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PokemonSetup {
    /// `p1` or `p2`.
    pub side: String,
    /// Its place in the team, from 1.
    pub place: usize,
    /// Its species, as Showdown has it.
    pub species: String,
    /// What each side has for it.
    pub fields: Vec<SetupField>,
}

/// One thing about a Pokémon as the battle begins, such as its Attack.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetupField {
    /// Such as `atk`, or `move 1`.
    pub field: String,
    /// What Showdown has.
    pub showdown: String,
    /// What the engine has, or `None` if it couldn't set the battle up.
    pub engine: Option<String>,
}

impl SetupField {
    /// Whether the engine has something different.
    #[must_use]
    pub fn differs(&self) -> bool {
        self.engine
            .as_ref()
            .is_some_and(|engine| *engine != self.showdown)
    }
}

/// Each Pokémon as the battle begins, from Showdown's snapshot and the engine.
pub(super) fn setup(scenario: &Scenario, showdown: &Snapshot) -> Setup {
    let (engine, engine_error) = match check::set_up(scenario) {
        Ok(state) => (
            Some(SideId::ALL.map(|side| starting_pokemon::on_engine(&state, side))),
            None,
        ),
        Err(why) => (None, Some(why)),
    };
    let mut pokemon = Vec::new();
    for (index, side) in showdown.sides.iter().enumerate() {
        for (place, ours) in side.pokemon.iter().enumerate() {
            let Some(ours) = ours else { continue };
            // One the engine doesn't have differs in everything, rather than being left out.
            let theirs = engine.as_ref().map(|engine| {
                let pokemon = engine[index].get(place);
                pokemon.map(StartingPokemon::fields).unwrap_or_default()
            });
            let fields = paired_fields(
                &StartingPokemon::on_showdown(ours).fields(),
                theirs.as_deref(),
            );
            pokemon.push(PokemonSetup {
                side: format!("p{}", index + 1),
                place: place + 1,
                species: ours.species.clone(),
                fields,
            });
        }
    }
    Setup {
        engine_error,
        pokemon,
    }
}

/// Showdown's fields beside the engine's, by name, in Showdown's order, then any the
/// engine has that Showdown doesn't, such as an extra move.
fn paired_fields(
    showdown: &[(String, String)],
    engine: Option<&[(String, String)]>,
) -> Vec<SetupField> {
    const NOTHING: &str = "(nothing)";
    let find = |fields: &[(String, String)], name: &str| {
        fields
            .iter()
            .find(|(field, _)| field == name)
            .map_or_else(|| NOTHING.to_owned(), |(_, value)| value.clone())
    };
    let mut paired: Vec<_> = showdown
        .iter()
        .map(|(field, value)| SetupField {
            field: field.clone(),
            showdown: value.clone(),
            engine: engine.map(|engine| find(engine, field)),
        })
        .collect();
    for (field, value) in engine.unwrap_or_default() {
        if !showdown.iter().any(|(name, _)| name == field) {
            paired.push(SetupField {
                field: field.clone(),
                showdown: NOTHING.to_owned(),
                engine: Some(value.clone()),
            });
        }
    }
    paired
}

#[cfg(test)]
mod tests {
    use serde_json::Value as Json;

    use super::*;
    use crate::verdict::{Mismatch, Place, Verdict};
    use crate::view::tests::{traced, view, view_of, view_with_a_different_speed};

    #[test]
    fn the_engine_sets_the_example_up_as_showdown_does() {
        let view = view();
        assert_eq!(view.setup.engine_error, None);
        assert_eq!(view.setup.pokemon.len(), 4);
        assert_eq!(view.setup.differences().count(), 0);
        let first = &view.setup.pokemon[0];
        assert_eq!((first.side.as_str(), first.place), ("p1", 1));
        assert!(first.fields.iter().any(|f| f.field == "move 1"));
    }

    #[test]
    fn a_different_stat_before_the_battle_is_found() {
        let view = view_with_a_different_speed();
        let found: Vec<_> = view.setup.differences().collect();
        assert_eq!(found.len(), 1);
        let (pokemon, field) = found[0];
        assert_eq!(
            (pokemon.side.as_str(), pokemon.place, field.field.as_str()),
            ("p2", 1, "spe")
        );
        assert_ne!(field.engine.as_deref(), Some(field.showdown.as_str()));
    }

    #[test]
    fn a_field_only_the_engine_has_is_shown() {
        let field = |name: &str, value: &str| (name.to_owned(), value.to_owned());
        let showdown = [field("move 1", "protect 10/10")];
        let engine = [
            field("move 1", "protect 10/10"),
            field("move 2", "tackle 35/35"),
        ];
        let paired = paired_fields(&showdown, Some(&engine));
        assert_eq!(paired.len(), 2);
        assert!(!paired[0].differs());
        assert_eq!(paired[1].field, "move 2");
        assert_eq!(paired[1].showdown, "(nothing)");
        assert!(paired[1].differs());
    }

    /// Changes each thing in a Pokémon's snapshot, one at a time. The check and the page have
    /// to agree on whether that's a difference.
    #[test]
    fn the_check_and_the_page_compare_the_same_things() {
        let (scenario, recording, trace) = traced();
        let snapshot = serde_json::to_value(&recording.setup.sides[0].pokemon[0]).unwrap();
        let mut compared = Vec::new();
        for (path, changed) in changes(&snapshot) {
            let mut other = recording.clone();
            let mut pokemon = snapshot.clone();
            *pokemon.pointer_mut(&path).unwrap() = changed;
            other.setup.sides[0].pokemon[0] = serde_json::from_value(pokemon).unwrap();
            let verdict = check::check(&scenario, &other).verdict;
            let checked = matches!(&verdict, Verdict::Mismatch(Mismatch::Difference(d))
                if matches!(&d.place, Place::Setup { path: found, .. } if *found == path));
            let shown = view_of(&scenario, &other, &trace).unwrap();
            let shown = shown.setup.differences().count();
            assert_eq!(shown, usize::from(checked), "{path}: {verdict}");
            if checked {
                compared.push(path);
            }
        }
        for path in [
            "/species",
            "/hp",
            "/maxhp",
            "/ability",
            "/stats/spe",
            "/moves/0/1",
        ] {
            assert!(compared.iter().any(|p| p == path), "{path} isn't compared");
        }
        assert!(!compared.iter().any(|p| p == "/speed"));
    }

    /// Every value inside some JSON, by its path, with another of the same type.
    fn changes(value: &Json) -> Vec<(String, Json)> {
        let within = |key: &str, value: &Json| -> Vec<(String, Json)> {
            let inner = changes(value).into_iter();
            inner
                .map(|(path, to)| (format!("/{key}{path}"), to))
                .collect()
        };
        match value {
            Json::Object(map) => map.iter().flat_map(|(k, v)| within(k, v)).collect(),
            Json::Array(list) => {
                let list = list.iter().enumerate();
                list.flat_map(|(i, v)| within(&i.to_string(), v)).collect()
            }
            Json::String(text) => vec![(String::new(), format!("{text}x").into())],
            Json::Number(n) => vec![(String::new(), (n.as_i64().unwrap() + 1).into())],
            Json::Null | Json::Bool(_) => vec![(String::new(), "x".into())],
        }
    }
}
