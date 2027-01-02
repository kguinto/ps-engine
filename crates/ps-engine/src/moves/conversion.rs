//! Conversion: its user becomes the type of the first move it knows.
//!
//! Its `onHit` reads the type of the move in its user's first move slot, from the
//! move's data, and fails, `-fail` with `[still]`, if the user has that type already,
//! an added one included. Otherwise it sets the user's types to it alone
//! (`set_type.rs`), taking away any type added, and says so:
//! `-start|p1a: Porygon2|typechange|Ice`.

use super::MoveHooks;
use crate::moves::HitOutcome;
use crate::pokemon_types::PokemonType;

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, _, target| {
        let pokemon = battle.state.pokemon(target);
        let first = pokemon.moves()[0].id;
        let kind = battle.patch.moves[first.as_str()].r#type;
        if pokemon.types().contains(&kind) {
            return Ok(HitOutcome::Failed);
        }
        battle.set_type(target, vec![PokemonType::Typed(kind)]);
        battle.say_types(target, None);
        Ok(HitOutcome::Did)
    },
};
