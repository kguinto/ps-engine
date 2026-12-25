//! Unaware: ignores the stat stages of whoever its holder fights (Showdown's
//! `onAnyModifyBoost`, `modify_boost.rs`).
//!
//! When its holder uses a move at a Pokémon, that Pokémon's Defense, Special Defense
//! and evasion stages count as 0; when a Pokémon uses a move at its holder, that
//! Pokémon's Attack, Defense, Special Attack and accuracy stages do. Defense is in both,
//! as Body Press attacks with it. Its holder's own stages are left alone, and so are
//! those of anyone not in the move. Mold Breaker's move ignores it.

use crate::effects::Hooks;

pub(super) const HOOKS: Hooks = Hooks {
    any_modify_boost: Some(|_, holder, pokemon, active, boosts| {
        if holder == pokemon {
            return;
        }
        if active.user == holder && active.target == pokemon {
            boosts.def = 0;
            boosts.spd = 0;
            boosts.evasion = 0;
        }
        if active.user == pokemon && active.target == holder {
            boosts.atk = 0;
            boosts.def = 0;
            boosts.spa = 0;
            boosts.accuracy = 0;
        }
    }),
    ..Hooks::NONE
};
