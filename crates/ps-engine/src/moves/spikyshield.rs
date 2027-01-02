//! Spiky Shield: Protect (`moves/protect.rs`), which also hurts a Pokémon that touches its
//! user.
//!
//! It works as Protect does, against the same counter (`conditions/stall.rs`), and says
//! it started as `-singleturn|p1a: Chesnaught|move: Protect`. Its condition stops the
//! same moves, as Showdown's `onTryHit` at priority 3, saying
//! `-activate|p1a: Chesnaught|move: Protect`; then, if the move makes contact, it takes
//! an eighth of its user's maximum HP: `-damage|p2a: Garchomp|160/183|[from] Spiky
//! Shield|[of] p1a: Chesnaught`, naming the condition, which Showdown names as the move
//! alone. A move that gets through, or that doesn't make contact, isn't hurt.
//!
//! It also holds the state struct [`SpikyShield`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use super::{MoveHooks, protect};
use crate::arithmetic::hp_share;
use crate::conditions::Volatile;
use crate::effects::Hooks;
use crate::moves::HitOutcome;
use crate::try_hit::TryHit;
use crate::{Arg, Effect, MoveId};
use serde::{Deserialize, Serialize};

/// What the condition does at the moments the event runner runs: it stops a move with
/// Protect's flag aimed at its holder, at priority 3, and hurts a move's user that makes
/// contact.
pub(crate) const EVENTS: Hooks = Hooks {
    try_hit: Some(TryHit {
        priority: 3,
        run: |battle, _, at| {
            if protect::gets_through(battle, at, true)? {
                return Ok(true);
            }
            protect::turn_away(battle, at);
            if protect::makes_contact(at) {
                let max = battle.state.pokemon(at.user).stats().hp;
                let amount = hp_share(max, 1, 8);
                battle.damage_by_move_condition_of(at.user, amount, id(), at.target)?;
            }
            Ok(false)
        },
    }),
    ..Hooks::NONE
};

fn id() -> MoveId {
    MoveId::new("spikyshield").expect("Spiky Shield is a move")
}

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| {
        let shown = Arg::KindedEffect(Effect::Move(protect::id()));
        protect::start(battle, user, Volatile::SpikyShield(SpikyShield {}), shown);
        Ok(HitOutcome::Did)
    },
};

/// Spiky Shield's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct SpikyShield {}
