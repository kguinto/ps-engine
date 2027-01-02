//! No Retreat: its user raises its Attack, Defense, Special Attack, Special Defense and
//! Speed by 1 each, and can't switch out for as long as it stays on the field.
//!
//! It fails, `-fail`, if its user has used it since it came in (Showdown's `onTry`).
//! Otherwise it raises the stats, then starts its condition on its user, which traps it
//! with `trapped`, unlinked to anyone (`conditions/trapped.rs`), saying
//! `-activate|p1a: Falinks|trapped`, then `-start|p1a: Falinks|move: No Retreat`. If its
//! user is trapped that way already, as by Mean Look or Jaw Lock, Champions keeps the
//! condition but says nothing of it, so the move still can't be used again, where
//! Showdown's other formats drop it. The condition does nothing else, and Baton Pass
//! passes it on, though not the trap.
//!
//! Before 2026.9.9 it's the base game's No Retreat. The condition says only
//! `-start|p1a: Falinks|move: No Retreat`, and traps its holder itself as each turn
//! starts (its `onTrapPokemon`, in the `TrapPokemon` event, `trap_pokemon.rs`), which
//! leaves a Ghost type free. A user already trapped by a move such as Mean Look gets only
//! the stat raises, with no condition, so it can use the move again.
//!
//! It also holds the state struct [`NoRetreat`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use super::MoveHooks;
use crate::battle::Battle;
use crate::conditions::{ConditionHooks, Volatile, trapped};
use crate::effects::{Hooks, Trap};
use crate::moves::HitOutcome;
use crate::status_guards::Refusal;
use crate::{Arg, Effect, MoveId, PatchId, Visibility};
use serde::{Deserialize, Serialize};

/// Its id, the move's and the condition's.
const ID: &str = "noretreat";

/// The first patch whose Showdown has Champions' No Retreat, whose condition starts
/// `trapped` rather than trapping its holder itself.
pub(crate) const STARTS_TRAPPED_FROM: PatchId = PatchId {
    year: 2026,
    month: 9,
    day: 9,
};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: Some(|battle, user| {
        let used = battle.state.pokemon(user).volatiles().contains(ID);
        used.then_some(Refusal::Loud)
    }),
    try_hit: None,
    hit: |battle, user, _| {
        if battle.state.pokemon(user).hp() == 0 {
            return Ok(HitOutcome::Failed);
        }
        let no_retreat = Arg::Effect(Effect::Move(MoveId::new(ID).expect("No Retreat is a move")));
        if traps_itself(battle) {
            // Showdown's `onTry` takes the condition off the move for a user that's
            // trapped already, which leaves the result to the stats it raised.
            if trapped::has(battle, user) {
                return Ok(HitOutcome::Nothing);
            }
            battle.start_volatile(user, Volatile::NoRetreat(NoRetreat {}), None);
            battle.add_start(user, no_retreat);
            return Ok(HitOutcome::Did);
        }
        battle.start_volatile(user, Volatile::NoRetreat(NoRetreat {}), None);
        if trapped::start_unlinked(battle, user) {
            battle.add_start(user, no_retreat);
        }
        Ok(HitOutcome::Did)
    },
};

/// Whether the condition traps its holder itself, as it does before
/// [`STARTS_TRAPPED_FROM`]. From then on it has no handler in the `TrapPokemon` event,
/// so [`EVENTS`]' is left out there (`trap_pokemon.rs`).
pub(crate) fn traps_itself(battle: &Battle<'_>) -> bool {
    battle.state.patch() < STARTS_TRAPPED_FROM
}

/// What the condition does at the moments the event runner runs: as each turn starts,
/// before [`STARTS_TRAPPED_FROM`], it traps its holder openly, unless it's a Ghost type.
pub(crate) const EVENTS: Hooks = Hooks {
    trap_pokemon: Some(Trap {
        priority: 0,
        run: |battle, _, pokemon, traps| traps.try_trap(battle, pokemon, false),
    }),
    ..Hooks::NONE
};

/// What the condition does: nothing. It lasts while its holder is on the field.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: None,
    end: None,
    no_copy: false,
    visibility: Visibility::Log,
};

/// No Retreat's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct NoRetreat {}
