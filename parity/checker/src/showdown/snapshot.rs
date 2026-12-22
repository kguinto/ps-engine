//! Writes the engine's state in the form the harness takes Showdown's: the parts of a
//! battle that are compared after each step (`recording::Snapshot`).
//!
//! Pokémon are listed in the order their team was entered, with `None` for those that
//! weren't brought. The only slot condition the engine has is Revival Blessing's, while
//! its user's player chooses whom to revive; there's an entry for each slot on the
//! field. It has no side conditions with layers.

use std::collections::BTreeMap;

use ps_engine::{BattleState, Pokemon, PokemonId, Position, SideId, Slot};

use crate::recording::{PokemonSnapshot, SideCondition, SideSnapshot, Snapshot, Timed};

/// The state, as compared.
#[must_use]
pub fn snapshot(state: &BattleState) -> Snapshot {
    let lasting = |lasting: Option<(String, u8)>| -> Timed {
        lasting
            .map(|(id, turns)| (id, Some(u32::from(turns))))
            .into_iter()
            .collect()
    };
    Snapshot {
        turn: u32::from(state.turn()),
        weather: lasting(state.weather().map(|w| (w.id.to_string(), w.turns))),
        terrain: lasting(state.terrain().map(|t| (t.id.to_string(), t.turns))),
        field: state
            .field()
            .iter()
            .map(|(id, turns)| (id.to_string(), Some(u32::from(*turns))))
            .collect(),
        sides: SideId::ALL.map(|side| side_snapshot(state, side)),
    }
}

fn side_snapshot(state: &BattleState, side: SideId) -> SideSnapshot {
    let info = state.side(side);
    SideSnapshot {
        conditions: info
            .conditions()
            .iter()
            .map(|(id, turns)| {
                let condition = SideCondition {
                    duration: Some(u32::from(*turns)),
                    layers: None,
                };
                (id.to_string(), condition)
            })
            .collect(),
        slots: [Slot::A, Slot::B][..state.game_type().active_per_side()]
            .iter()
            .map(|&slot| {
                // Revival Blessing's slot condition, on its user's slot until it revives.
                let reviving = state.reviving() == Some(Position::new(side, slot));
                reviving
                    .then(|| ("revivalblessing".to_owned(), Some(1)))
                    .into_iter()
                    .collect()
            })
            .collect(),
        pokemon: (0..)
            .zip(info.pokemon())
            .map(|(index, pokemon)| {
                info.lineup()
                    .contains(&index)
                    .then(|| pokemon_snapshot(state, PokemonId { side, index }, pokemon))
            })
            .collect(),
    }
}

fn pokemon_snapshot(state: &BattleState, id: PokemonId, pokemon: &Pokemon) -> PokemonSnapshot {
    let table = pokemon.stats();
    PokemonSnapshot {
        species: pokemon.species().to_string(),
        // Showdown counts a fainted Pokémon as off the field, though it keeps its place.
        position: state
            .position(id)
            .filter(|_| pokemon.hp() > 0)
            .map(|position| position.to_string()),
        hp: pokemon.hp(),
        maxhp: table.hp,
        status: if pokemon.marked_fainted() {
            Some("fnt".to_owned())
        } else {
            pokemon.status().map(|status| written(&status))
        },
        item: pokemon.item().map(|item| item.to_string()),
        ability: pokemon.ability().to_string(),
        types: pokemon.types().iter().map(written).collect(),
        stats: BTreeMap::from([
            ("atk".to_owned(), table.atk),
            ("def".to_owned(), table.def),
            ("spa".to_owned(), table.spa),
            ("spd".to_owned(), table.spd),
            ("spe".to_owned(), table.spe),
        ]),
        boosts: pokemon
            .boosts()
            .changed()
            .map(|(stat, stage)| (written(&stat), stage))
            .collect(),
        speed: pokemon.recorded_speed(),
        volatiles: pokemon
            .volatiles()
            .iter()
            .map(|(name, turns)| (name.to_string(), turns.map(u32::from)))
            .collect(),
        moves: pokemon
            .moves()
            .iter()
            .map(|slot| (slot.id.to_string(), slot.pp, slot.max_pp))
            .collect(),
    }
}

/// How the engine saves something that's saved as text, such as `Dragon` or `atk`, which
/// is also how Showdown writes it.
fn written<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .expect("it's saved as text")
}
