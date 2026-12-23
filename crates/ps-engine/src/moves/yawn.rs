//! Yawn: makes its target drowsy, so that it falls asleep at the end of the next turn.
//!
//! It fails if its target has a status already. Insomnia, Sweet Veil, Electric Terrain
//! and Safeguard keep the drowsiness off, each saying so (`status_guards.rs`), and then
//! nothing more is said. The drowsiness itself isn't ported: if it would start, the
//! battle stops.

use std::borrow::Cow;

use super::MoveHooks;
use crate::{Effect, MoveId, StepError};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: Some(|battle, _, target| battle.state.pokemon(target).status().is_none()),
    hit: |battle, user, target| {
        let pokemon = battle.state.pokemon(target);
        // Showdown's `addVolatile` fails, loudly, on a Pokémon that's drowsy already.
        if pokemon.hp() == 0 || pokemon.volatiles().contains("yawn") {
            return Ok(false);
        }
        let yawn = Effect::Move(MoveId::new("yawn").expect("a move"));
        if battle
            .volatile_refused(target, "yawn", user, yawn)?
            .is_some()
        {
            return Ok(true);
        }
        Err(StepError::Unported(Cow::Borrowed("Yawn's drowsiness")))
    },
};
