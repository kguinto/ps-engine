//! Aura Wheel: Morpeko's attack, an Electric move in its Full Belly Mode and a Dark move
//! in its Hangry Mode, which Hunger Switch changes between at the end of each turn.
//!
//! Its own `onModifyType` picks its type by its user's forme as it's used
//! (`modify_type.rs`). Its `onTry` fails it for a Pokémon that isn't a Morpeko, marking
//! the move `[still]` and saying `-fail|p1a: Snorlax|move: Aura Wheel` and a hint, as
//! Showdown's returns `null`. The raise to its user's Speed is in its data.

use super::AttackHooks;
use crate::battle::Battle;
use crate::effects::Hooks;
use crate::modify_type::ModifyType;
use crate::status_guards::Refusal;
use crate::{Arg, Effect, LineKind, MoveId, PokemonId, Tag, TypeName};

/// Its hooks for when it's used: it fails for anyone but a Morpeko.
pub(super) const HOOKS: AttackHooks = AttackHooks {
    try_use: Some(try_use),
    ..AttackHooks::NONE
};

/// Its own handler in the `ModifyType` event: Dark for Morpeko in its Hangry Mode,
/// otherwise Electric.
pub(crate) const EVENTS: Hooks = Hooks {
    modify_type: Some(ModifyType {
        priority: 0,
        run: |battle, user, usable| {
            usable.kind = Some(if species(battle, user).name == "Morpeko-Hangry" {
                TypeName::Dark
            } else {
                TypeName::Electric
            });
        },
    }),
    ..Hooks::NONE
};

/// The species data of a Pokémon's forme now.
fn species(battle: &Battle<'_>, pokemon: PokemonId) -> &'static ps_data::Species {
    battle.patch.pokedex[battle.state.pokemon(pokemon).species().data_id()]
}

/// Its `onTry`: only a Morpeko, in either forme, can use it.
fn try_use(battle: &mut Battle<'_>, user: PokemonId) -> Option<Refusal> {
    let data = species(battle, user);
    if data.base_species.as_deref().unwrap_or(&data.name) == "Morpeko" {
        return None;
    }
    battle
        .attr_last_move(Tag::Still, None)
        .expect("a move with one hit has no animation to take back before its onTry");
    let id = MoveId::new("aurawheel").expect("a move");
    let args = vec![battle.pokemon_arg(user), Arg::Effect(Effect::Move(id))];
    battle.add(LineKind::Fail, args);
    let hint = "Only a Pokemon whose form is Morpeko or Morpeko-Hangry can use this move.";
    battle.add(LineKind::Hint, vec![Arg::Text(hint.into())]);
    Some(Refusal::Quiet)
}
