//! Defog: lowers the target's evasion, clears the screens off its side and the hazards
//! off both sides, and ends the terrain.
//!
//! As Showdown's `onHit`, in this order:
//! - The target's evasion drops by 1, as a change its user causes through the move, so
//!   Mirror Armor turns it back (`stat_changes.rs`). Defog gets past a substitute, but a
//!   target behind one keeps its evasion, unless the move gets past it in full, as
//!   under Infiltrator (Showdown's `infiltrates`).
//! - Off the target's side go Reflect, Light Screen, Aurora Veil, Safeguard and Mist,
//!   each saying so as it would end on its own, then the hazards, each with a
//!   `-sideend` line naming Defog and its user (`moves/hazard_clearing.rs`).
//! - Off its user's side go the hazards, the same way.
//! - The terrain ends, as Showdown's `clearTerrain` (`terrain_change.rs`).
//!
//! The move worked if the evasion dropped or a hazard went from either side; ending a
//! screen or the terrain doesn't count. If not, it fails, though what it ended stays
//! ended.

use super::MoveHooks;
use super::hazard_clearing;
use crate::battle::Battle;
use crate::conditions::{At, Substitute};
use crate::moves::HitOutcome;
use crate::{BoostStat, Effect, MoveId, PokemonId, StepError};

/// The conditions on the target's side that go before its hazards, in Showdown's order.
/// Mist isn't ported, so no side has it.
const SCREENS: [&str; 5] = ["reflect", "lightscreen", "auroraveil", "safeguard", "mist"];

pub(super) const HOOKS: MoveHooks = MoveHooks {
    try_use: None,
    try_hit: None,
    hit,
};

fn hit(
    battle: &mut Battle<'_>,
    user: PokemonId,
    target: PokemonId,
) -> Result<HitOutcome, StepError> {
    let defog = MoveId::new("defog").expect("a move");
    let mut success = false;
    let behind_substitute = battle
        .state
        .pokemon(target)
        .volatiles()
        .get::<Substitute>()
        .is_some();
    let infiltrates = battle.active_move.is_some_and(|active| active.infiltrates);
    if !behind_substitute || infiltrates {
        let changes = [(BoostStat::Evasion, -1)];
        success = battle.boost(target, &changes, Some(user), Effect::Move(defog), false)?;
    }
    for id in SCREENS {
        battle.end_condition(At::Side(target.side, id));
    }
    let cause = Some((defog, user));
    if hazard_clearing::clear(battle, target.side, cause) {
        success = true;
    }
    if hazard_clearing::clear(battle, user.side, cause) {
        success = true;
    }
    battle.clear_terrain()?;
    Ok(HitOutcome::from(success))
}
