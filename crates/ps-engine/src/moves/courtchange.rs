//! Court Change: the two sides swap their conditions.
//!
//! It's aimed at the whole field, and its code is the field's `onHitField`. Each of the
//! side conditions on Showdown's list that's on the user's side or its foe's goes to the
//! other side, keeping its turns left (`conditions/side_swap.rs`): of those in
//! Champions, Aurora Veil, Light Screen, Reflect, Safeguard, Spikes, Stealth Rock, Sticky
//! Web, Tailwind and Toxic Spikes. Quick Guard and Wide Guard aren't on the list and stay
//! where they are. If anything moved it says `-swapsideconditions`, then
//! `-activate|p1a: Cinderace|move: Court Change`; if nothing did, it fails.
//!
//! Showdown's code for a battle of four sides, which rotates them instead, can't be
//! reached in Champions' doubles.

use super::MoveHooks;
use crate::moves::HitOutcome;
use crate::{Arg, Effect, LineKind, MoveId};

/// The side conditions it swaps, from Showdown's list, leaving out those Champions
/// doesn't have, whose ids no side condition can have here anyway.
const SWAPPED: [&str; 9] = [
    "lightscreen",
    "reflect",
    "spikes",
    "safeguard",
    "tailwind",
    "toxicspikes",
    "stealthrock",
    "stickyweb",
    "auroraveil",
];

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| {
        if !battle.swap_side_conditions(user.side, &SWAPPED) {
            return Ok(HitOutcome::Failed);
        }
        battle.add(LineKind::SwapSideConditions, Vec::new());
        let id = MoveId::new("courtchange").expect("Court Change is a move");
        let args = vec![
            battle.pokemon_arg(user),
            Arg::KindedEffect(Effect::Move(id)),
        ];
        battle.add(LineKind::Activate, args);
        Ok(HitOutcome::Did)
    },
};
