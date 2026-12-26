//! Steel Roller: fails without a terrain, and ends the terrain once it hits.
//!
//! Its own `onTry` fails it loudly, `-fail|p1a: Copperajah` and `[still]`, once the log
//! says it was used, when there's no terrain (`move_checks.rs`). Its own `onHit`, as it
//! hits its target, or its own `onAfterSubDamage` for a hit its target's substitute
//! takes (`moves/substitute.rs`), clears the terrain as Showdown's `clearTerrain` does:
//! its `-fieldend` line, then everyone reacts to the change (`terrain_change.rs`). Unlike
//! Ice Spinner's, neither asks whether its user still has HP.

use super::AttackHooks;
use crate::effects::Hooks;
use crate::status_guards::Refusal;

/// What it does as it's used and as it hits.
pub(super) const HOOKS: AttackHooks = AttackHooks {
    try_use: Some(|battle, _| {
        let terrain = battle.state.field().terrain().is_some();
        (!terrain).then_some(Refusal::Loud)
    }),
    hit: Some(|battle, _, _| battle.clear_terrain().map(|_| ())),
    ..AttackHooks::NONE
};

/// Its own handler in the `AfterSubDamage` event.
pub(crate) const EVENTS: Hooks = Hooks {
    after_sub_damage: Some(|battle, _| battle.clear_terrain().map(|_| ())),
    ..Hooks::NONE
};
