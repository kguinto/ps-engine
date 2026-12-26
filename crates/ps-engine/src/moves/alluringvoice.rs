//! Alluring Voice and Burning Jealousy: attacks whose side effect acts only on a target
//! whose stats rose this turn.
//!
//! Each has a side effect that always happens, rolled as any other's
//! (`t1:p1a:alluringvoice:p2a:effect`, `side_effects.rs`). Its code then asks whether a
//! change to the target's stats raised any this turn (Showdown's `statsRaisedThisTurn`,
//! `turn_history.rs`): a raise from a move, an ability or an item counts, but not stages
//! copied or swapped, as Psych Up's, which aren't a change through Showdown's `boost`.
//! It's forgotten as the next turn starts, and as the target leaves the field. If it
//! did, Alluring Voice confuses the target (`conditions/confusion.rs`) and Burning
//! Jealousy tries to burn it, as Showdown's `trySetStatus` (`set_status.rs`). Neither
//! acts behind a substitute, as no side effect's code does.

use super::AttackHooks;
use crate::Effect;
use crate::StatusId;
use crate::battle::Battle;
use crate::conditions::confusion;
use crate::damage::Hit;
use crate::side_effects;

/// Alluring Voice.
pub(super) const ALLURING_VOICE: AttackHooks = AttackHooks {
    side_effect: Some(|battle, hit| {
        if raised(battle, hit) {
            let effect = Effect::Move(hit.usable.id);
            confusion::try_start(battle, hit.target, hit.user, effect)?;
        }
        Ok(())
    }),
    ..AttackHooks::NONE
};

/// Burning Jealousy.
pub(super) const BURNING_JEALOUSY: AttackHooks = AttackHooks {
    side_effect: Some(|battle, hit| {
        if raised(battle, hit) {
            side_effects::give_status(battle, hit, StatusId::Brn)?;
        }
        Ok(())
    }),
    ..AttackHooks::NONE
};

/// Whether a change to the target's stats raised any this turn.
fn raised(battle: &Battle<'_>, hit: &Hit<'_>) -> bool {
    battle.state.pokemon(hit.target).turn_history().stats_raised
}
