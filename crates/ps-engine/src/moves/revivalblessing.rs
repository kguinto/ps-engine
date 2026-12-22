//! Revival Blessing: its user's player picks a Pokémon of theirs that has fainted, which
//! comes back with half its HP.
//!
//! It fails if no Pokémon its side brought has fainted. Otherwise Showdown marks the
//! user's slot and switches the user out in name only, which stops the turn with a
//! switch request for its slot (`self_switch.rs`), the user shown as `reviving`. The
//! choice is read and the Pokémon revived by `replacements.rs`.

use super::MoveHooks;
use crate::PokemonId;

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_hit: Some(|battle, user, _| {
        battle.state.side(user.side).lineup().iter().any(|&index| {
            battle.fainted(PokemonId {
                side: user.side,
                index,
            })
        })
    }),
    hit: |battle, user, _| {
        battle.revive_later(user);
        Ok(true)
    },
};
