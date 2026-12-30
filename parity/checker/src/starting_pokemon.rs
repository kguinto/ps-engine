//! What's compared about each Pokémon before a battle starts: its species, HP, item,
//! ability, stats and moves, which the engine works out when it sets the battle up.
//!
//! This is the only list of them. The check (`check.rs`) and a battle's page
//! (`view/setup.rs`) both compare [`StartingPokemon`], so they can't disagree about what
//! differs. Taking a Pokémon apart by name means that a new field in Showdown's snapshot
//! doesn't compile until it's either compared or named as left out.

use std::collections::BTreeMap;

use ps_engine::{BattleState, Pokemon, SideId};
use serde::Serialize;

use crate::recording::PokemonSnapshot;

/// What's compared about a Pokémon before the battle.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct StartingPokemon {
    species: String,
    hp: u16,
    maxhp: u16,
    ability: String,
    item: Option<String>,
    /// Stats other than HP.
    stats: BTreeMap<String, u16>,
    /// Each move, with its PP and most PP.
    moves: Vec<(String, u8, u8)>,
}

impl StartingPokemon {
    /// Showdown's, from its snapshot.
    #[must_use]
    pub fn on_showdown(snapshot: &PokemonSnapshot) -> Self {
        let PokemonSnapshot {
            species,
            hp,
            maxhp,
            ability,
            item,
            stats,
            moves,
            // Not compared until a step is, because the engine doesn't keep them before the
            // battle starts.
            position: _,
            status: _,
            types: _,
            boosts: _,
            speed: _,
            volatiles: _,
            illusion: _,
        } = snapshot;
        Self {
            species: species.clone(),
            hp: *hp,
            maxhp: *maxhp,
            ability: ability.clone(),
            item: item.clone(),
            stats: stats.clone(),
            moves: moves.clone(),
        }
    }

    /// The engine's, in Showdown's form.
    #[must_use]
    pub fn on_engine(pokemon: &Pokemon) -> Self {
        let stats = pokemon.stats();
        let stat = |name: &str, value| (name.to_owned(), value);
        Self {
            species: pokemon.species().to_string(),
            hp: pokemon.hp(),
            maxhp: stats.hp,
            ability: pokemon.ability().to_string(),
            item: pokemon.item().map(|item| item.to_string()),
            stats: BTreeMap::from([
                stat("atk", stats.atk),
                stat("def", stats.def),
                stat("spa", stats.spa),
                stat("spd", stats.spd),
                stat("spe", stats.spe),
            ]),
            moves: pokemon
                .moves()
                .iter()
                .map(|slot| (slot.id.to_string(), slot.pp, slot.max_pp))
                .collect(),
        }
    }

    /// Everything that's compared, as names and text to show, such as `atk` or `move 1`.
    #[must_use]
    pub fn fields(&self) -> Vec<(String, String)> {
        let Self {
            species,
            hp,
            maxhp,
            ability,
            item,
            stats,
            moves,
        } = self;
        let field = |name: &str, value: String| (name.to_owned(), value);
        let mut fields = vec![
            field("species", species.clone()),
            field("hp", hp.to_string()),
            field("maxhp", maxhp.to_string()),
            field("ability", ability.clone()),
            field("item", item.clone().unwrap_or_else(|| "(none)".to_owned())),
        ];
        fields.extend(
            stats
                .iter()
                .map(|(name, value)| field(name, value.to_string())),
        );
        fields.extend(moves.iter().enumerate().map(|(i, (id, pp, most))| {
            field(&format!("move {}", i + 1), format!("{id} {pp}/{most}"))
        }));
        fields
    }
}

/// A side's Pokémon on the engine, in team order.
#[must_use]
pub fn on_engine(state: &BattleState, side: SideId) -> Vec<StartingPokemon> {
    let pokemon = state.side(side).pokemon();
    pokemon.iter().map(StartingPokemon::on_engine).collect()
}
