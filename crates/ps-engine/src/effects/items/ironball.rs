//! Iron Ball: halves its holder's Speed, as Showdown's `onModifySpe` (`speed.rs`), and
//! keeps it on the ground, even a Flying type, so Ground moves hit it and terrains
//! affect it (`grounded.rs`).
//!
//! It also makes a Ground move hit a Flying-type holder for neutral damage, whatever its
//! other type, as Showdown's `onEffectiveness` does: it sets every one of the holder's
//! types to neutral, not only Flying, so a Corviknight takes a Ground move normally
//! rather than doubled for being a Steel type (`damage.rs`). It doesn't when Gravity or
//! Ingrain grounds the holder already; Showdown also checks Smack Down, which isn't
//! ported. Its Fling power is for Fling, which isn't ported, nor is anything that makes
//! an item do nothing, such as Klutz, Embargo or Magic Room.

use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::effects::Hooks;
use crate::moves::{gravity, ingrain};
use crate::speed::ModifySpe;
use crate::{ItemId, PokemonId, TypeName};

pub(super) const HOOKS: Hooks = Hooks {
    modify_spe: Some(ModifySpe {
        priority: 0,
        run: |_, _, speed| speed.chain(Modifier::HALF),
    }),
    ..Hooks::NONE
};

/// Whether the target's Iron Ball makes a move of this type neutral against each of
/// its types.
pub(crate) fn makes_neutral(battle: &Battle<'_>, kind: TypeName, target: PokemonId) -> bool {
    let pokemon = battle.state.pokemon(target);
    kind == TypeName::Ground
        && pokemon.item() == ItemId::new("ironball")
        && pokemon.types().contains(&TypeName::Flying)
        && !gravity::on(battle)
        && !ingrain::has(battle, target)
}
