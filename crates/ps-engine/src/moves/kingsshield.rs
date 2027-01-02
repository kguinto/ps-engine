//! King's Shield: Protect (`moves/protect.rs`) against attacks only, which also lowers
//! the Attack of a Pokémon that touches its user.
//!
//! It works as Protect does, against the same counter (`conditions/stall.rs`), and says
//! it started as `-singleturn|p1a: Aegislash|Protect`. Aegislash takes its Shield Forme
//! just before using it, through Stance Change (`effects/abilities/stancechange.rs`).
//! Its condition stops the moves Protect does but for status moves, which get through, as
//! Showdown's `onTryHit` at priority 3, saying `-activate|p1a: Aegislash|move: Protect`;
//! then, if the move makes contact, it lowers its user's Attack by 1, caused by the
//! condition's holder through the move, as Showdown's `boost` (`stat_changes.rs`), so
//! Defiant or Competitive may answer. A move that gets through, or that doesn't make
//! contact, isn't punished.
//!
//! It also holds the state struct [`KingsShield`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use super::{MoveHooks, protect};
use crate::conditions::Volatile;
use crate::effects::Hooks;
use crate::moves::HitOutcome;
use crate::try_hit::TryHit;
use crate::{Arg, BoostStat, Effect, MoveId};
use serde::{Deserialize, Serialize};

/// What the condition does at the moments the event runner runs: it stops an attack with
/// Protect's flag aimed at its holder, at priority 3, and lowers the Attack of a move's
/// user that makes contact.
pub(crate) const EVENTS: Hooks = Hooks {
    try_hit: Some(TryHit {
        priority: 3,
        run: |battle, _, at| {
            if protect::gets_through(battle, at, false)? {
                return Ok(true);
            }
            protect::turn_away(battle, at);
            if protect::makes_contact(at) {
                let cause = Effect::Move(id());
                battle.boost(
                    at.user,
                    &[(BoostStat::Atk, -1)],
                    Some(at.target),
                    cause,
                    false,
                )?;
            }
            Ok(false)
        },
    }),
    ..Hooks::NONE
};

fn id() -> MoveId {
    MoveId::new("kingsshield").expect("King's Shield is a move")
}

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| {
        let shown = Arg::Effect(Effect::Move(protect::id()));
        protect::start(battle, user, Volatile::KingsShield(KingsShield {}), shown);
        Ok(HitOutcome::Did)
    },
};

/// King's Shield's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct KingsShield {}
