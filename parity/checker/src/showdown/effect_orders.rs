//! Writes the number the engine gave each effect state as it started (`StartOrder`) in
//! the form the harness takes Showdown's `effectOrder`: `recording::EffectOrders`, laid
//! out as the rest of a snapshot is (`snapshot.rs`).
//!
//! Showdown always has a state for the weather, the terrain, and each Pokémon's status,
//! ability and item, even when there's none of them; such a state has 0, which is what
//! the engine's `StartOrder::NONE` stands for.

use ps_engine::conditions::{ConditionKind, Conditions};
use ps_engine::{BattleState, Pokemon, SideId, Slot};

use crate::recording::{EffectOrders, Ordered, PokemonOrders, SideOrders};

/// The numbers, as compared.
#[must_use]
pub fn effect_orders(state: &BattleState) -> EffectOrders {
    let field = state.field();
    EffectOrders {
        weather: field.weather().map_or(0, |state| state.order().number()),
        terrain: field.terrain().map_or(0, |state| state.order().number()),
        field: ordered(field.pseudo_weather()),
        sides: SideId::ALL.map(|side| side_orders(state, side)),
    }
}

fn side_orders(state: &BattleState, side: SideId) -> SideOrders {
    let info = state.side(side);
    SideOrders {
        conditions: ordered(info.conditions()),
        slots: [Slot::A, Slot::B][..state.game_type().active_per_side()]
            .iter()
            .map(|&slot| ordered(info.slot_conditions(slot)))
            .collect(),
        pokemon: (0..)
            .zip(info.pokemon())
            .map(|(index, pokemon)| {
                info.lineup()
                    .contains(&index)
                    .then(|| pokemon_orders(pokemon))
            })
            .collect(),
    }
}

fn pokemon_orders(pokemon: &Pokemon) -> PokemonOrders {
    PokemonOrders {
        status: pokemon.status_order().number(),
        ability: pokemon.ability_order().number(),
        item: pokemon.item_order().number(),
        volatiles: ordered(pokemon.volatiles()),
    }
}

/// Conditions by Showdown's id, with each one's number.
fn ordered<C: ConditionKind>(conditions: &Conditions<C>) -> Ordered {
    conditions
        .iter()
        .map(|state| (state.condition().id().to_owned(), state.order().number()))
        .collect()
}
