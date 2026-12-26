//! Mimicry: its holder takes the terrain's type, Electric, Grass, Fairy or Psychic, and
//! its own species' types again once there's no terrain.
//!
//! Showdown's `onTerrainChange` runs as the terrain starts, changes or ends
//! (`terrain_change.rs`), and its `onStart` runs it alone, as its holder comes in at
//! switch-in priority -1 or gets the ability. It reads the terrain directly, whether or
//! not its holder is on the ground. If the holder's types, an added one included,
//! already are those, nothing happens. Otherwise it sets them (`set_type.rs`) and, on a
//! terrain, says so: `-start|p1a: Stunfisk|typechange|Electric|[from] ability:
//! Mimicry`; with no terrain, `-activate|p1a: Stunfisk|ability: Mimicry` then
//! `-end|p1a: Stunfisk|typechange|[silent]`. A holder that has transformed
//! (`transform.rs`) goes back to the types of its own species, not those it copied, and
//! says so as on a terrain, then with no terrain adds a hint saying why.

use crate::battle::Battle;
use crate::conditions::Terrain;
use crate::effects::{Hook, Hooks};
use crate::pokemon_types::PokemonType;
use crate::trace::Bearer;
use crate::{AbilityId, Arg, Effect, Handler, LineKind, PokemonId, StepError, Tag, TypeName};

pub(super) const HOOKS: Hooks = Hooks {
    switch_in: Some(Hook {
        priority: -1,
        run: |battle, holder| {
            battle.run_single_event(
                effect(),
                Bearer::Pokemon(holder),
                Handler::TerrainChange,
                |battle| {
                    react(battle, holder);
                    Ok(())
                },
            )
        },
    }),
    terrain_change: Some(|battle, holder| {
        react(battle, holder);
        Ok::<(), StepError>(())
    }),
    ..Hooks::NONE
};

fn effect() -> Effect {
    Effect::Ability(AbilityId::new("mimicry").expect("an ability"))
}

/// Its `onTerrainChange`: the holder takes the terrain's type, or its species' types.
fn react(battle: &mut Battle<'_>, holder: PokemonId) {
    let terrain = battle
        .state
        .field()
        .terrain()
        .map(|state| *state.condition());
    let types: Vec<TypeName> = match terrain {
        Some(Terrain::ElectricTerrain) => vec![TypeName::Electric],
        Some(Terrain::GrassyTerrain) => vec![TypeName::Grass],
        Some(Terrain::MistyTerrain) => vec![TypeName::Fairy],
        Some(Terrain::PsychicTerrain) => vec![TypeName::Psychic],
        None => {
            let species = battle.state.pokemon(holder).base_species();
            battle.patch.pokedex[species.data_id()].types.clone()
        }
    };
    let types: Vec<PokemonType> = types.into_iter().map(PokemonType::Typed).collect();
    if battle.state.pokemon(holder).listed_types(true) == types {
        return;
    }
    battle.set_type(holder, types);
    let transformed = battle.state.pokemon(holder).transformed();
    if terrain.is_some() || transformed {
        battle.say_types(holder, Some(effect()));
        if terrain.is_none() {
            let hint = "Transform Mimicry changes you to your original un-transformed types.";
            battle.add(LineKind::Hint, vec![Arg::Text(hint.into())]);
        }
    } else {
        let args = vec![battle.pokemon_arg(holder), Arg::Effect(effect())];
        battle.add(LineKind::Activate, args);
        let args = vec![
            battle.pokemon_arg(holder),
            Arg::Text("typechange".into()),
            Arg::Tag(Tag::Silent, None),
        ];
        battle.add(LineKind::VolatileEnd, args);
    }
}
