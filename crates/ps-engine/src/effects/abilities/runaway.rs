//! Run Away, as Champions changes it: its holder can always switch out, whatever would
//! trap it.
//!
//! As each turn starts, its handlers in the `TrapPokemon` and `MaybeTrapPokemon` events
//! set its holder free and stop its player being told it might be trapped, at priority
//! -10, so after everything else in them (`trap_pokemon.rs`), as a Shed Shell does
//! (`effects/items/shedshell.rs`). A holder of both runs Run Away's first, as an
//! ability's handler comes before an item's at the same priority, which changes
//! nothing. It can still be told it might be trapped facing a Mega Gengar, as the
//! warning that a foe might trap comes afterwards (`trap_warning.rs`). It says nothing
//! in the log, and does nothing while its holder's ability is suppressed. It doesn't
//! free a Pokémon locked into a move, which is trapped as the request is made
//! (`options/lock.rs`).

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
