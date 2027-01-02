//! Lock-On: its user's next move against the target can't miss, until the end of the
//! next turn.
//!
//! It fails (`-fail`) if its user already has the condition (Showdown's `onTryHit`).
//! Otherwise it starts a condition on its user, not on the target, noting the target
//! (Showdown's `effectState.source`), and says `-activate|p1a: Porygon-Z|move:
//! Lock-On|[of] p2a: Snorlax`. The condition lasts 2 turns, counting the one it starts
//! in, and counts down last at the end of the turn, as it has no `onResidual`
//! (`end_of_turn.rs`). It ends saying nothing, and Baton Pass leaves it behind
//! (Showdown's `noCopy`).
//!
//! While it's there, its holder's moves aimed at the Pokémon it noted, and at no other:
//!
//! - reach it even out of reach, as in the middle of Dig: the condition's
//!   `onSourceInvulnerability`, at priority 1, which lets the move through before the
//!   two-turn move's condition, at 0, can make it dodge (`invulnerability.rs`);
//! - can't miss, with no accuracy roll: its `onSourceAccuracy` (`accuracy.rs`).
//!
//! Showdown compares the Pokémon themselves, so the move still works on the target if
//! it leaves and comes back while the condition lasts, and not on another Pokémon that
//! takes its place.
//!
//! It also holds the state struct [`LockOn`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use crate::moves::HitOutcome;
use serde::{Deserialize, Serialize};

use super::{MoveHooks, OwnTryHit};
use crate::accuracy::AccuracyCheck;
use crate::battle::Battle;
use crate::conditions::{ConditionHooks, Volatile};
use crate::effects::Hooks;
use crate::invulnerability::{Invulnerability, Reach};
use crate::trace::Bearer;
use crate::{Arg, Effect, LineKind, MoveId, PokemonId, Visibility};

/// How many turns the condition lasts, counting the one it starts in.
const TURNS: u8 = 2;

fn effect() -> Effect {
    Effect::Move(MoveId::new("lockon").expect("Lock-On is a move"))
}

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: Some(OwnTryHit::Check(|battle, user, _| {
        battle
            .state
            .pokemon(user)
            .volatiles()
            .get::<LockOn>()
            .is_none()
    })),
    hit: |battle, user, target| {
        let condition = Volatile::LockOn(LockOn { source: target });
        battle.start_volatile(user, condition, Some(TURNS));
        let args = vec![
            battle.pokemon_arg(user),
            Arg::Effect(effect()),
            Arg::of(battle.pokemon_arg(target)),
        ];
        battle.add(LineKind::Activate, args);
        Ok(HitOutcome::Did)
    },
};

/// What the condition does beyond its hooks: it lasts 2 turns, ends saying nothing, and
/// Baton Pass doesn't pass it on.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: true,
    residual: None,
    end: None,
    no_copy: true,
    // It has no line of its own: the `-activate` is the move's.
    visibility: Visibility::Internal,
};

/// What the condition does at the moments the event runner runs: its holder's moves
/// against the Pokémon it noted reach it (`onSourceInvulnerability`, priority 1) and
/// can't miss (`onSourceAccuracy`).
pub(crate) const EVENTS: Hooks = Hooks {
    source_invulnerability: Some(Invulnerability {
        priority: 1,
        run: |battle, holder, user, target, _| {
            Ok(locked_on(battle, holder, user, target).then_some(Reach::Reached))
        },
    }),
    source_accuracy: Some(AccuracyCheck {
        priority: 0,
        run: |battle, holder, user, target, _| Ok(locked_on(battle, holder, user, target)),
    }),
    ..Hooks::NONE
};

/// Whether `holder`'s condition is on `user`, and noted `target`.
fn locked_on(battle: &Battle<'_>, holder: Bearer, user: PokemonId, target: PokemonId) -> bool {
    let Bearer::Pokemon(holder) = holder else {
        return false;
    };
    holder == user
        && battle
            .state
            .pokemon(holder)
            .volatiles()
            .get::<LockOn>()
            .is_some_and(|state| state.source == target)
}

/// Lock-On's state: the Pokémon its holder locked on to, which Showdown keeps as the
/// condition's `effectState.source`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct LockOn {
    /// The move's target.
    pub source: PokemonId,
}
