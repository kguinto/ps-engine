//! Outrage, Thrash, Petal Dance and Raging Fury: attacks aimed at a foe at random that
//! lock their user into using them for 2 or 3 turns, then leave it confused.
//!
//! Each has no code of its own in Showdown: once it has hit, its `self` effect starts
//! the `lockedmove` condition on its user, or starts it again (`conditions/lockedmove.rs`),
//! which does the rest.

use super::AttackHooks;
use crate::battle::Battle;
use crate::conditions::lockedmove;
use crate::{PokemonId, StepError};

pub(super) const HOOKS: AttackHooks = AttackHooks {
    self_hit: Some(start),
    ..AttackHooks::NONE
};

/// Starts the rampage, or keeps it going, once the move being used has hit.
fn start(battle: &mut Battle<'_>, user: PokemonId) -> Result<(), StepError> {
    let id = battle
        .active_move
        .as_ref()
        .map(|active| active.id)
        .expect("a move is being used");
    lockedmove::start(battle, user, id)
}
