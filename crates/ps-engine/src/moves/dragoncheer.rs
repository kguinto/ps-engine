//! Dragon Cheer: raises its ally's critical-hit stage, by 2 if the ally is a Dragon type
//! and by 1 otherwise.
//!
//! It starts a condition on the ally, saying `-start|p1a: Garchomp|move: Dragon Cheer`,
//! which keeps whether the ally was a Dragon type then (Showdown's
//! `effectState.hasDragonType`), so a change of type later, as by Mega Evolution, doesn't
//! change it. It fails if the ally has it already. The condition adds to its holder's
//! critical-hit stage (`damage.rs`), and lasts while its holder is on the field.
//!
//! Its `onStart` fails on a Pokémon with Focus Energy's raise (`moves/focusenergy.rs`),
//! once its state is numbered. Psych Up copies it, silently (`moves/psychup.rs`).
//! Showdown's Costar copies it too, which isn't ported.
//!
//! In Champions the move has the sound flag, which will matter once Soundproof is
//! ported: it keeps sound moves from landing, an ally's included.
//!
//! It also holds the state struct [`DragonCheer`], which the matching variant of
//! [`Volatile`](crate::conditions::Volatile) wraps.

use super::MoveHooks;
use crate::Visibility;
use crate::conditions::{ConditionHooks, Volatile};
use crate::moves::HitOutcome;
use crate::{Arg, Effect, MoveId, TypeName};
use serde::{Deserialize, Serialize};

/// What the condition does beyond raising the stage: it lasts while its holder is on the
/// field.
pub(crate) const CONDITION: ConditionHooks = ConditionHooks {
    lasts: false,
    residual: None,
    end: None,
    no_copy: false,
    visibility: Visibility::Log,
};

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit: |battle, _, target| {
        let pokemon = battle.state.pokemon(target);
        if pokemon.volatiles().get::<DragonCheer>().is_some() {
            return Ok(HitOutcome::Failed);
        }
        if super::focusenergy::has(battle, target) {
            let on_field = battle.state.position(target).is_some();
            battle.take_start_order(on_field);
            return Ok(HitOutcome::Failed);
        }
        let dragon = battle
            .state
            .pokemon(target)
            .types()
            .contains(&TypeName::Dragon);
        battle.start_volatile(target, Volatile::DragonCheer(DragonCheer { dragon }), None);
        let cheer = Effect::Move(MoveId::new("dragoncheer").expect("Dragon Cheer is a move"));
        battle.add_start(target, Arg::Effect(cheer));
        Ok(HitOutcome::Did)
    },
};

/// Dragon Cheer's state: whether its holder was a Dragon type when it started, which
/// Showdown keeps as `effectState.hasDragonType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct DragonCheer {
    /// It was a Dragon type, so its stage goes up by 2 rather than 1.
    pub dragon: bool,
}
