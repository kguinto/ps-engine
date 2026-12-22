//! Curse, used by a Pokémon that isn't a Ghost type: lowers its Speed and raises its
//! Attack and Defense, in that order, with no roll. Champions' Curse does it in its own
//! code (`onHit`), so a stat that can't go any further says so, as with any status
//! move's, and the move fails, with `-fail`, if none of the three can change. Who
//! it's aimed at, its user, is settled when it's chosen (`moves::target_type`).
//!
//! A Ghost type's Curse halves its own HP and curses its target, which then loses a
//! quarter of its HP at the end of each turn. That needs a condition with its own state,
//! so it stops the battle as unported until conditions are redesigned (#203).

use std::borrow::Cow;

use super::MoveHooks;
use crate::{BoostStat, Effect, MoveId, StepError, TypeName};

/// The changes, in the order Showdown makes them.
const CHANGES: [(BoostStat, i8); 3] = [
    (BoostStat::Spe, -1),
    (BoostStat::Atk, 1),
    (BoostStat::Def, 1),
];

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_hit: None,
    hit: |battle, user, _| {
        let pokemon = battle.state.pokemon(user);
        if pokemon.types().contains(&TypeName::Ghost) {
            return Err(StepError::Unported(Cow::Borrowed(
                "Curse from a Ghost type",
            )));
        }
        let boosts = pokemon.boosts();
        let changes = CHANGES
            .iter()
            .any(|&(stat, by)| (-6..=6).contains(&(boosts.get(stat) + by)));
        let curse = Effect::Move(MoveId::new("curse").expect("Curse is a move"));
        battle.boost(user, &CHANGES, curse, false);
        Ok(changes)
    },
};
