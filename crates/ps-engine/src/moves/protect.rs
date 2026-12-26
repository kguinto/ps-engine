//! Protect and Detect: for the rest of the turn, moves that Protect blocks don't reach
//! their user. Detect is a copy of Protect, which starts Protect's own condition.
//!
//! It works only if someone still has to act this turn, and, used again straight after
//! another move of its family, only against the counter's odds (`conditions/stall.rs`).
//! When it works it starts a condition on its user for the turn, which says so, then
//! starts the counter or lengthens its odds.
//!
//! The condition stops a move with Protect's flag before its accuracy is checked, saying
//! `-activate|p2a: Snorlax|move: Protect`, as Showdown's `onTryHit` at priority 3, after
//! Psychic Terrain's, run by the event runner (`try_hit.rs`). Dragon Darts, while it's to
//! hit each of its targets once, is stopped without a word, and is to hit only the other
//! from now on (`smart_target.rs`).
//!
//! What the condition does is shared with the copies of Protect that punish a move that
//! makes contact, as Spiky Shield (`moves/spikyshield.rs`), and partly with the guards
//! that protect a whole side, as Quick Guard (`moves/quickguard.rs`): whether a move gets
//! through, and how a protection says it stopped one.
//!
//! It also holds the state struct [`Protect`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use std::borrow::Cow;

use ps_data::{MoveCategory, MoveFlag};

use super::MoveHooks;
use crate::Visibility;
use crate::battle::Battle;
use crate::conditions::{ConditionHooks, Volatile};
use crate::effects::Hooks;
use crate::try_hit::{MoveAtTarget, TryHit};
use crate::{AbilityId, Arg, Effect, LineKind, MoveId, PokemonId, StepError};
use serde::{Deserialize, Serialize};

/// What the condition does beyond blocking moves: it lasts until the end of the turn,
/// and ends saying nothing.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: None,
    end: None,
    no_copy: false,
    visibility: Visibility::Log,
};

/// What the condition does at the moments the event runner runs: it stops a move with
/// Protect's flag aimed at its holder, at priority 3.
pub(crate) const EVENTS: Hooks = Hooks {
    try_hit: Some(TryHit {
        priority: 3,
        run: |battle, _, at| {
            if gets_through(battle, at, true)? {
                return Ok(true);
            }
            turn_away(battle, at);
            Ok(false)
        },
    }),
    ..Hooks::NONE
};

/// Whether a move gets through a protection of the Protect family at its target:
/// Showdown's `checkMoveBypassesProtect`. It does if it lacks Protect's flag, or, for a
/// protection that lets status moves through (`block_status` false), as King's Shield's
/// does, if it's a status move.
///
/// # Errors
///
/// A move whose user's ability lets it through, as Champions' Unseen Fist does for a
/// contact move at reduced damage, isn't ported, and stops the battle.
pub(crate) fn gets_through(
    battle: &Battle<'_>,
    at: &MoveAtTarget<'_>,
    block_status: bool,
) -> Result<bool, StepError> {
    let flags = &at.usable.data.flags;
    if !flags.contains(&MoveFlag::Protect)
        || (!block_status && at.usable.category == MoveCategory::Status)
    {
        return Ok(true);
    }
    // Showdown's `HitProtect` event, which only Unseen Fist answers. It checks the
    // move's flag, not Protective Pads, which Champions lacks anyway.
    let unseen_fist = AbilityId::new("unseenfist").expect("an ability");
    if battle.state.pokemon(at.user).ability() == unseen_fist && at.usable.contact {
        return Err(StepError::Unported(Cow::Borrowed(
            "ability: Unseen Fist through Protect, as Champions has it",
        )));
    }
    Ok(false)
}

/// What the protections that keep a move from their holder alone share once they stop
/// it, as Protect's `onTryHit` and those of its copies that punish contact do: they say
/// `-activate|p2a: Snorlax|move: Protect`, unless the move is Dragon Darts aimed to hit
/// each of its targets once, which is stopped without a word and is to hit only the
/// other from now on (`smart_target.rs`), then end a rampage of the move's user that
/// has just begun.
pub(crate) fn turn_away(battle: &mut Battle<'_>, at: &mut MoveAtTarget<'_>) {
    if !std::mem::take(at.smart) {
        battle.add_activate(at.target, Arg::Effect(Effect::Move(id())));
    }
    crate::conditions::lockedmove::reset_by_protect(battle, at.user);
}

/// Whether a move stopped by a protection makes contact with its holder, as Showdown's
/// `checkMoveMakesContact` asks before a protection punishes it. Protective Pads would
/// keep it from doing so, but Champions lacks that item.
pub(crate) fn makes_contact(at: &MoveAtTarget<'_>) -> bool {
    at.usable.contact
}

/// Starts a condition of the Protect family on its user for the turn, saying so with
/// `-singleturn` and `shown`, then starts the counter or lengthens its odds, as each
/// such move's `volatileStatus` and `onHit` do.
pub(crate) fn start(battle: &mut Battle<'_>, user: PokemonId, volatile: Volatile, shown: Arg) {
    battle.start_volatile(user, volatile, Some(1));
    let args = vec![battle.pokemon_arg(user), shown];
    battle.add(LineKind::SingleTurn, args);
    battle.add_stall(user);
}

/// The move, which the lines of its copies name too.
pub(crate) fn id() -> MoveId {
    MoveId::new("protect").expect("Protect is a move")
}

/// Whether the effect that stopped a move at a target in the `TryHit` event is a
/// protection of the Protect family, which isn't a failure: each one's handler gives
/// Showdown's `NOT_FAIL` (`move_result.rs`).
pub(crate) fn blocked(effect: Effect) -> bool {
    const FAMILY: [&str; 6] = [
        "banefulbunker",
        "kingsshield",
        "protect",
        "quickguard",
        "spikyshield",
        "wideguard",
    ];
    matches!(effect, Effect::Move(id) if FAMILY.contains(&id.as_str()))
}

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, _| {
        let shown = Arg::Effect(Effect::Move(id()));
        start(battle, user, Volatile::Protect(Protect {}), shown);
        Ok(true)
    },
};

/// Protect's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Protect {}
