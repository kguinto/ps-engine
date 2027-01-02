//! Baneful Bunker: Protect (`moves/protect.rs`), which also poisons a Pokémon that
//! touches its user.
//!
//! It works as Protect does, against the same counter (`conditions/stall.rs`), and says
//! it started as `-singleturn|p1a: Toxapex|move: Protect`. Its condition stops the same
//! moves, as Showdown's `onTryHit` at priority 3, saying
//! `-activate|p1a: Toxapex|move: Protect`; then, if the move makes contact, it tries to
//! poison the move's user, as Showdown's `trySetStatus` with the move as the cause
//! (`set_status.rs`): a Pokémon that has a status already, or can't be poisoned, is left
//! as it is, without a word, as the move names no status of its own. A move that gets
//! through, or that doesn't make contact, isn't punished.
//!
//! Before patch 2026.9.9, Showdown names no cause, so it takes the condition itself, which
//! isn't a move ([`poisons_as_condition`]): an effect that stops the poison and says so
//! only for a move with no side effects, as Safeguard on the attacker's side, then says
//! nothing.
//!
//! It also holds the state struct [`BanefulBunker`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use super::{MoveHooks, protect};
use crate::battle::Battle;
use crate::conditions::Volatile;
use crate::effects::Hooks;
use crate::moves::HitOutcome;
use crate::try_hit::TryHit;
use crate::{Arg, Effect, MoveId, PatchId, StatusId};
use serde::{Deserialize, Serialize};

/// What the condition does at the moments the event runner runs: it stops a move with
/// Protect's flag aimed at its holder, at priority 3, and poisons a move's user that
/// makes contact.
pub(crate) const EVENTS: Hooks = Hooks {
    try_hit: Some(TryHit {
        priority: 3,
        run: |battle, _, at| {
            if protect::gets_through(battle, at, true)? {
                return Ok(true);
            }
            protect::turn_away(battle, at);
            if protect::makes_contact(at) {
                let cause = Effect::Move(id());
                battle.try_set_status(at.user, StatusId::Psn, at.target, cause)?;
            }
            Ok(false)
        },
    }),
    ..Hooks::NONE
};

/// The first patch whose Showdown names the move as the cause of the poison, rather than
/// its condition.
const MOVE_AS_CAUSE_FROM: PatchId = PatchId {
    year: 2026,
    month: 9,
    day: 9,
};

/// Whether `effect` is Baneful Bunker poisoning as its condition, not as a move, as before
/// patch 2026.9.9: Showdown's `this.effect` with no cause named.
pub(crate) fn poisons_as_condition(battle: &Battle<'_>, effect: Effect) -> bool {
    effect == Effect::Move(id()) && battle.state.patch() < MOVE_AS_CAUSE_FROM
}

fn id() -> MoveId {
    MoveId::new("banefulbunker").expect("Baneful Bunker is a move")
}

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| {
        let shown = Arg::KindedEffect(Effect::Move(protect::id()));
        protect::start(
            battle,
            user,
            Volatile::BanefulBunker(BanefulBunker {}),
            shown,
        );
        Ok(HitOutcome::Did)
    },
};

/// Baneful Bunker's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct BanefulBunker {}
