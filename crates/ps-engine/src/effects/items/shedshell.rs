//! Shed Shell: its holder can always switch out, whatever would trap it.
//!
//! As each turn starts, its handlers in the `TrapPokemon` and `MaybeTrapPokemon` events
//! set its holder free and stop its player being told it might be trapped, at priority
//! -10, so after everything else in them: Ingrain, a move such as Mean Look, partial
//! trapping and a foe's Shadow Tag (`trap_pokemon.rs`). So its holder's request never
//! says it's trapped, and its switch is accepted (`options/restrictions.rs`). It can
//! still say it might be, facing a Mega Gengar, as the warning that a foe might trap
//! comes afterwards (`trap_warning.rs`). It says nothing in the log. It doesn't free a
//! Pokémon locked into a move, such as one recharging or striking with a two-turn move,
//! which is trapped as the request is made, after the events (`options/lock.rs`). While
//! its holder ignores its item, as under Klutz or Magic Room, it does nothing
//! (`ignored_items.rs`). Its Fling power is for Fling (`moves/fling.rs`).

use crate::effects::{Hooks, Trap};

pub(super) const HOOKS: Hooks = Hooks {
    trap_pokemon: Some(Trap {
        priority: -10,
        run: |_, _, _, traps| traps.trapped = crate::pokemon::Trapping::No,
    }),
    maybe_trap_pokemon: Some(Trap {
        priority: -10,
        run: |_, _, _, traps| traps.maybe_trapped = false,
    }),
    ..Hooks::NONE
};
