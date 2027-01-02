//! Minimize: raises its user's evasion by 2 stages, and makes it an easy mark for the
//! moves that stomp on a small target.
//!
//! Its data raises evasion first, as Showdown's `runMoveEffects` makes its `boosts`
//! before its `volatileStatus` (`status_move.rs`). Then it starts a condition on its user
//! (`minimize`), as Showdown's `addVolatile`: effects that keep conditions off are asked
//! (`status_guards.rs`), and a user that has it already keeps it, without a word, as its
//! `onRestart` gives `null`, so the move doesn't fail for that. Starting it says nothing.
//! It lasts while its holder is on the field, and Baton Pass leaves it behind (`noCopy`).
//!
//! While it's there, a move with the `minimize` flag, such as Body Slam or Heavy Slam:
//!
//! - can't miss its holder: the condition's `onAccuracy` (`accuracy.rs`);
//! - does twice the damage to it, as a final modifier: its `onSourceModifyDamage`
//!   (`damage/final_modifiers.rs`).
//!
//! Showdown counts the move as having done something if the condition started, even when
//! evasion was already at +6; the engine counts only the raise then, as for any status
//! move that raises a stat (`status_move.rs`).
//!
//! It also holds the state struct [`Minimize`], which the matching variant of
//! [`Volatile`] wraps.

use crate::moves::HitOutcome;
use ps_data::MoveFlag;
use serde::{Deserialize, Serialize};

use super::MoveHooks;
use crate::accuracy::AccuracyCheck;
use crate::arithmetic::Modifier;
use crate::battle::Battle;
use crate::conditions::{ConditionHooks, Volatile};
use crate::effects::{Hooks, ModifyDamage};
use crate::{Effect, MoveId, Visibility};

/// Its id, which its condition shares.
const ID: &str = "minimize";

fn effect() -> Effect {
    Effect::Move(MoveId::new(ID).expect("Minimize is a move"))
}

/// Whether a move stomps on a small target: its `minimize` flag.
fn stomps(battle: &Battle<'_>, id: MoveId) -> bool {
    battle.patch.moves[id.as_str()]
        .flags
        .contains(&MoveFlag::Minimize)
}

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, user, target| {
        // Showdown's `addVolatile`, whose result counts with the evasion it raised.
        let pokemon = battle.state.pokemon(target);
        if pokemon.hp() == 0 {
            return Ok(HitOutcome::Failed);
        }
        // The condition's `onRestart` gives `null`.
        if pokemon.volatiles().get::<Minimize>().is_some() {
            return Ok(HitOutcome::Quiet);
        }
        if let Some(refusal) = battle.volatile_refused(target, ID, user, effect())? {
            return Ok(refusal.into());
        }
        battle.start_volatile(target, Volatile::Minimize(Minimize {}), None);
        Ok(HitOutcome::Did)
    },
};

/// What the condition does beyond the moments the event runner runs: it lasts while its
/// holder is on the field, says nothing, and Baton Pass leaves it behind.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: None,
    end: None,
    no_copy: true,
    visibility: Visibility::Internal,
};

/// What the condition does at the moments the event runner runs: a move with the
/// `minimize` flag can't miss its holder, and does twice the damage to it.
pub(crate) const EVENTS: Hooks = Hooks {
    accuracy: Some(AccuracyCheck {
        priority: 0,
        run: |battle, _, _, _, id| Ok(stomps(battle, id)),
    }),
    source_modify_damage: Some(ModifyDamage {
        priority: 0,
        run: |battle, _, hit, _| Ok(stomps(battle, hit.usable.id).then_some(Modifier::DOUBLE)),
    }),
    ..Hooks::NONE
};

/// Minimize's state: it has none of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Minimize {}
