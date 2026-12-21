//! Each Pokémon as the battle begins, Showdown's beside the engine's: the stats, HP,
//! PP, item and ability the engine works out when it sets a battle up. The engine's
//! side comes from [`check::setup`], so a view shows exactly what the checker compares.

use serde::{Deserialize, Serialize};

use crate::check;
use crate::recording::{PokemonSnapshot, Scenario, Snapshot};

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
    let (engine, engine_error) = match check::setup(scenario, showdown) {
        Ok(engine) => (Some(engine), None),
        Err(why) => (None, Some(why)),
    };
    let mut pokemon = Vec::new();
    for (index, side) in showdown.sides.iter().enumerate() {
        for (place, ours) in side.pokemon.iter().enumerate() {
            let Some(ours) = ours else { continue };
            let theirs = engine
                .as_ref()
                .and_then(|engine| engine[index].get(place))
                .and_then(Option::as_ref);
            let fields = paired_fields(&setup_fields(ours), theirs.map(setup_fields).as_deref());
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

/// The fields the engine works out before a battle, as text, in a fixed order.
fn setup_fields(pokemon: &PokemonSnapshot) -> Vec<(String, String)> {
    let mut fields = vec![
        ("species".to_owned(), pokemon.species.clone()),
        ("hp".to_owned(), pokemon.hp.to_string()),
        ("maxhp".to_owned(), pokemon.maxhp.to_string()),
        ("ability".to_owned(), pokemon.ability.clone()),
        (
            "item".to_owned(),
            pokemon.item.clone().unwrap_or_else(|| "(none)".to_owned()),
        ),
    ];
    for stat in ["atk", "def", "spa", "spd", "spe"] {
        let value = pokemon.stats.get(stat).map(ToString::to_string);
        fields.push((
            stat.to_owned(),
            value.unwrap_or_else(|| "(nothing)".to_owned()),
        ));
    }
    for (i, (id, pp, max_pp)) in pokemon.moves.iter().enumerate() {
        fields.push((format!("move {}", i + 1), format!("{id} {pp}/{max_pp}")));
    }
    fields
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::tests::{view, view_with_a_different_speed};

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
}
