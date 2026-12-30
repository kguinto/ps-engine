//! Writes the engine's state in the form the harness takes Showdown's: the parts of a
//! battle that are compared after each step (`recording::Snapshot`). The numbers
//! effects' states were given as they started are written by `effect_orders.rs`.
//!
//! Pokémon are listed in the order their team was entered, with `None` for those that
//! weren't brought, and Illusion's disguise by the place of the one it looks like in
//! that order. There's an entry of slot conditions for each slot on the field. Of
//! the side conditions the engine has, Spikes and Toxic Spikes have layers.

use std::collections::BTreeMap;

use ps_engine::conditions::{ConditionKind, Conditions};
use ps_engine::{BattleState, CurrentAbilityState, Pokemon, PokemonId, SideId, Slot};

use crate::recording::{PokemonSnapshot, SideCondition, SideSnapshot, Snapshot, Timed};

/// The state, as compared.
///
/// # Errors
///
/// For a kind of ability state the checker doesn't know yet, named: it can't tell whether
/// it's Illusion's disguise.
pub fn snapshot(state: &BattleState) -> Result<Snapshot, String> {
    let field = state.field();
    let [p1, p2] = SideId::ALL.map(|side| side_snapshot(state, side));
    Ok(Snapshot {
        turn: u32::from(state.turn()),
        weather: field.weather().into_iter().map(entry).collect(),
        terrain: field.terrain().into_iter().map(entry).collect(),
        field: timed(field.pseudo_weather()),
        sides: [p1?, p2?],
        orders: super::effect_orders::effect_orders(state),
    })
}

fn side_snapshot(state: &BattleState, side: SideId) -> Result<SideSnapshot, String> {
    let info = state.side(side);
    Ok(SideSnapshot {
        conditions: info
            .conditions()
            .iter()
            .map(|state| {
                let condition = SideCondition {
                    duration: state.duration().map(u32::from),
                    layers: match state.condition() {
                        ps_engine::conditions::SideCondition::Spikes(spikes) => {
                            Some(u32::from(spikes.layers))
                        }
                        ps_engine::conditions::SideCondition::ToxicSpikes(spikes) => {
                            Some(u32::from(spikes.layers))
                        }
                        _ => None,
                    },
                };
                (state.condition().id().to_owned(), condition)
            })
            .collect(),
        slots: [Slot::A, Slot::B][..state.game_type().active_per_side()]
            .iter()
            .map(|&slot| timed(info.slot_conditions(slot)))
            .collect(),
        pokemon: (0..)
            .zip(info.pokemon())
            .map(|(index, pokemon)| {
                info.lineup()
                    .contains(&index)
                    .then(|| pokemon_snapshot(state, PokemonId { side, index }, pokemon))
                    .transpose()
            })
            .collect::<Result<_, _>>()?,
    })
}

/// Conditions by Showdown's id, with the turns each has left.
fn timed<C: ConditionKind>(conditions: &Conditions<C>) -> Timed {
    conditions.iter().map(entry).collect()
}

fn entry<C: ConditionKind>(state: &ps_engine::conditions::EffectState<C>) -> (String, Option<u32>) {
    (
        state.condition().id().to_owned(),
        state.duration().map(u32::from),
    )
}

fn pokemon_snapshot(
    state: &BattleState,
    id: PokemonId,
    pokemon: &Pokemon,
) -> Result<PokemonSnapshot, String> {
    let table = pokemon.stats();
    let illusion = disguise(pokemon.current_ability_state())
        .map_err(|unknown| format!("whether {unknown:?} is Illusion's disguise"))?;
    Ok(PokemonSnapshot {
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
        // Showdown's `types`, without a type added, nor Roost's condition taking Flying
        // away, which only its type checks see.
        types: pokemon.kept_types().iter().map(written).collect(),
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
        volatiles: timed(pokemon.volatiles()),
        moves: pokemon
            .moves()
            .iter()
            .map(|slot| (slot.id.to_string(), slot.pp, slot.max_pp))
            .collect(),
        illusion,
    })
}

/// The place of the one Illusion's disguise looks like, if the ability's state is one, or
/// the state itself as an error if it's of a kind the checker doesn't know yet: the tests
/// fail if there is one. Every kind is named, so that a new one has to be looked at here.
const fn disguise(state: CurrentAbilityState) -> Result<Option<u8>, CurrentAbilityState> {
    Ok(match state {
        CurrentAbilityState::Illusion { looks_like } => Some(looks_like.index),
        CurrentAbilityState::None
        | CurrentAbilityState::TraceSeeking
        | CurrentAbilityState::Unnerved
        | CurrentAbilityState::SlowStart { .. }
        | CurrentAbilityState::CudChew { .. }
        | CurrentAbilityState::RipenHalvingHit
        | CurrentAbilityState::SupremeOverlord { .. }
        | CurrentAbilityState::Disguise { .. }
        | CurrentAbilityState::Opportunist { .. }
        | CurrentAbilityState::BerserkWaiting
        | CurrentAbilityState::TypeChanged => None,
        // A kind added to the engine since.
        _ => return Err(state),
    })
}

/// How the engine saves something that's saved as text, such as `Dragon` or `atk`, which
/// is also how Showdown writes it.
fn written<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .expect("it's saved as text")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_ability_state_is_looked_at() {
        let unknown: Vec<CurrentAbilityState> =
            ps_engine::variant_examples::current_ability_states()
                .into_iter()
                .filter(|state| disguise(*state).is_err())
                .collect();
        assert!(unknown.is_empty(), "no disguise or none for {unknown:?}");
    }
}
