//! Ceaseless Edge and Stone Axe: once they've hit, they leave a hazard on the foes' side,
//! a layer of Spikes (`moves/spikes.rs`) or Stealth Rock (`moves/stealthrock.rs`).
//!
//! As their `onAfterHit`, for each target the hit did damage to, even 0, the hazard is
//! set as if by its own move, saying so, or not at all if the side can't take more:
//! three layers of Spikes, or Stealth Rock already there. Champions runs that even if the
//! user has fainted by then (`one_hit.rs`), but in the Showdown each patch before
//! 2026.6.17 is checked against, their own handler then does nothing. A hit a
//! substitute takes does the same, as their `onAfterSubDamage`, but only while the user
//! has HP left (`moves/substitute.rs`).
//! Their data gives them an empty side effect, so Sheer Force boosts them, and then
//! neither happens.

use super::AttackHooks;
use super::spikes;
use crate::battle::Battle;
use crate::conditions::{SideCondition, StealthRock};
use crate::effects::{self, Hooks};
use crate::{PatchId, PokemonId};

/// What Ceaseless Edge does after a hit.
pub(super) const CEASELESS_EDGE: AttackHooks = AttackHooks {
    after_hit: Some(|battle, user, _| {
        set(battle, user, "ceaselessedge");
        Ok(())
    }),
    ..AttackHooks::NONE
};

/// What Stone Axe does after a hit.
pub(super) const STONE_AXE: AttackHooks = AttackHooks {
    after_hit: Some(|battle, user, _| {
        set(battle, user, "stoneaxe");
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
        let id = if active.id.as_str() == "stoneaxe" {
            "stoneaxe"
        } else {
            "ceaselessedge"
        };
        set(battle, active.user, id);
        Ok(())
    }),
    ..Hooks::NONE
};

/// The first patch whose Showdown sets the hazard after a hit that leaves the user
/// fainted.
const AFTER_FAINTING_FROM: PatchId = PatchId {
    year: 2026,
    month: 6,
    day: 17,
};

/// Sets the hazard of the move `id` on its user's foes' side, unless Sheer Force took
/// the move's side effects away, or, before [`AFTER_FAINTING_FROM`], the user has
/// fainted.
fn set(battle: &mut Battle<'_>, user: PokemonId, id: &str) {
    let fainted = battle.state.pokemon(user).hp() == 0;
    if (fainted && battle.state.patch() < AFTER_FAINTING_FROM)
        || effects::drops_side_effects(battle, user, battle.patch.moves[id])
    {
        return;
    }
    let side = user.side.foe();
    if id == "stoneaxe" {
        let rocks = SideCondition::StealthRock(StealthRock {});
        battle.start_side_condition_saying(side, rocks, None);
    } else {
        spikes::lay(battle, side);
    }
}
