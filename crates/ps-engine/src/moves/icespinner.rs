//! Ice Spinner: ends the terrain once it has hurt its target.
//!
//! Its own `onAfterHit`, once the target's effects have reacted to the damage, even 0,
//! runs even if its user has fainted by then, as to a Rocky Helmet, as Champions runs it
//! (`one_hit.rs`). Its own `onAfterSubDamage`, for a hit its target's substitute takes,
//! runs only while its user has HP left (`moves/substitute.rs`).
//! Either clears the terrain as Showdown's `clearTerrain` does: its `-fieldend` line,
//! then everyone reacts to the change (`terrain_change.rs`). With no terrain, nothing
//! happens.

use super::AttackHooks;
use crate::effects::Hooks;

/// What it does after a hit.
pub(super) const HOOKS: AttackHooks = AttackHooks {
    after_hit: Some(|battle, _, _| battle.clear_terrain().map(|_| ())),
    ..AttackHooks::NONE
};

/// Its own handler in the `AfterSubDamage` event.
pub(crate) const EVENTS: Hooks = Hooks {
    after_sub_damage: Some(|battle, _| {
        let user = battle.active_move.map(|active| active.user);
        if user.is_some_and(|user| battle.state.pokemon(user).hp() > 0) {
            battle.clear_terrain()?;
        }
        Ok(())
    }),
    ..Hooks::NONE
};
