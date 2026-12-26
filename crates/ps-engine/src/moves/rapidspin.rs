//! Rapid Spin and Mortal Spin: once they've hit, they free their user and clear its side.
//!
//! Their data has the rest: Rapid Spin's side effect raises its user's Speed, and Mortal
//! Spin, which hits both foes, poisons each foe it hits (`side_effects.rs`). Those come
//! first, as part of the hit; then, as Showdown's `onAfterHit`, for each target the hit
//! did damage to, even 0, the user loses Leech Seed, with an `-end` line naming the move
//! and the user, then the hazards on its side go, each with its `-sideend` line
//! (`moves/hazard_clearing.rs`), then it's freed from partial trapping, with that
//! condition's own `-end` line (`conditions/partiallytrapped.rs`). Champions runs that
//! even if the user has fainted by then (`one_hit.rs`). A hit a substitute takes does the
//! same, as their `onAfterSubDamage`, but only while the user has HP left
//! (`moves/substitute.rs`). Under Sheer Force, which takes away their side effects,
//! neither happens.

use super::AttackHooks;
use super::hazard_clearing;
use crate::battle::Battle;
use crate::conditions::At;
use crate::effects::{self, Hooks};
use crate::{Arg, Effect, LineKind, MoveId, PokemonId};

/// What Rapid Spin does after a hit.
pub(super) const RAPID_SPIN: AttackHooks = AttackHooks {
    after_hit: Some(|battle, user, _| {
        free(battle, user, "rapidspin");
        Ok(())
    }),
    ..AttackHooks::NONE
};

/// What Mortal Spin does after a hit.
pub(super) const MORTAL_SPIN: AttackHooks = AttackHooks {
    after_hit: Some(|battle, user, _| {
        free(battle, user, "mortalspin");
        Ok(())
    }),
    ..AttackHooks::NONE
};

/// Their own handler in the `AfterSubDamage` event.
pub(crate) const EVENTS: Hooks = Hooks {
    after_sub_damage: Some(|battle, _| {
        let Some(active) = battle.active_move else {
            return Ok(());
        };
        if battle.state.pokemon(active.user).hp() == 0 {
            return Ok(());
        }
        let id = if active.id.as_str() == "mortalspin" {
            "mortalspin"
        } else {
            "rapidspin"
        };
        free(battle, active.user, id);
        Ok(())
    }),
    ..Hooks::NONE
};

/// Frees the user of the move `id` and clears its side, unless Sheer Force took the
/// move's side effects away.
fn free(battle: &mut Battle<'_>, user: PokemonId, id: &str) {
    let by = MoveId::new(id).expect("a move");
    let data = battle.patch.moves[id];
    if effects::drops_side_effects(battle, user, data) {
        return;
    }
    if battle.end_condition(At::Volatile(user, "leechseed")) {
        let seed = Effect::Move(MoveId::new("leechseed").expect("a move"));
        let args = vec![
            battle.pokemon_arg(user),
            Arg::BareEffect(seed),
            Arg::from_effect(Effect::Move(by)),
            Arg::of(battle.pokemon_arg(user)),
        ];
        battle.add(LineKind::VolatileEnd, args);
    }
    hazard_clearing::clear(battle, user.side, Some((by, user)));
    battle.end_condition(At::Volatile(user, "partiallytrapped"));
}
