//! Fake Out and First Impression: attacks that work only as their user's first move
//! action since it came in.
//!
//! Each counts its user's move actions (Showdown's `activeMoveActions`, kept on the
//! Pokémon and counted as each action starts, in `use_move.rs`, so a move stopped by a
//! flinch or paralysis counts too). Champions' own `onDisableMove` on each move disables
//! it as the turn starts once its user has had one, so its player can't choose it
//! (`options/restrictions.rs`). If it's used again in the same turn all the same, its
//! `onTry` fails it with a hint, as in the main games. Fake Out's flinch and First
//! Impression's power in Champions are in their data.

use super::AttackHooks;
use crate::battle::Battle;
use crate::effects::Hooks;
use crate::status_guards::Refusal;
use crate::{Arg, LineKind, MoveId, PokemonId};

/// Fake Out's hooks for when it's used: it fails after its user's first move action.
pub(super) const FAKE_OUT: AttackHooks = AttackHooks {
    try_use: Some(|battle, user| {
        try_use(battle, user, "Fake Out only works on your first turn out.")
    }),
    ..AttackHooks::NONE
};

/// First Impression's hooks for when it's used, as Fake Out's.
pub(super) const FIRST_IMPRESSION: AttackHooks = AttackHooks {
    try_use: Some(|battle, user| {
        try_use(
            battle,
            user,
            "First Impression only works on your first turn out.",
        )
    }),
    ..AttackHooks::NONE
};

/// What Fake Out does at the moments the event runner runs: it disables itself as the
/// turn starts once its user has had a move action (`onDisableMove`).
pub(super) const FAKE_OUT_EVENTS: Hooks = Hooks {
    disable_move: Some(|battle, _, pokemon, disabled| {
        if has_acted(battle, pokemon) {
            disabled.disable(MoveId::new("fakeout").expect("a move"));
        }
        Ok(())
    }),
    ..Hooks::NONE
};

/// What First Impression does at the moments the event runner runs, as Fake Out.
pub(super) const FIRST_IMPRESSION_EVENTS: Hooks = Hooks {
    disable_move: Some(|battle, _, pokemon, disabled| {
        if has_acted(battle, pokemon) {
            disabled.disable(MoveId::new("firstimpression").expect("a move"));
        }
        Ok(())
    }),
    ..Hooks::NONE
};

/// Whether a Pokémon has had a move action since it came in.
fn has_acted(battle: &Battle<'_>, pokemon: PokemonId) -> bool {
    battle.state.pokemon(pokemon).active_move_actions() > 0
}

/// Either move's `onTry`: it fails loudly, with a hint, if this isn't its user's first
/// move action since it came in. This one has already been counted.
fn try_use(battle: &mut Battle<'_>, user: PokemonId, hint: &'static str) -> Option<Refusal> {
    if battle.state.pokemon(user).active_move_actions() <= 1 {
        return None;
    }
    battle.add(LineKind::Hint, vec![Arg::Text(hint.into())]);
    Some(Refusal::Loud)
}
